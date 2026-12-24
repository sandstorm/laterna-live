//! The show's sound input for laterna-core's `Beat`: a thread reads the chosen input (laterna-base-media's audio,
//! cpal), hands levels and hits to the beat at once and the last seconds of sound once a second to a second thread,
//! which looks for the tempo in them (laterna-algo-audio-beat's net).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_algo_audio_beat::{Net, MEMORY};
use laterna_algo_audio_levels::{AutoGain, Levels, Meter};
use laterna_base_media::audio::{self, Feed};
use laterna_core::api::snapshot::Loudness;
use laterna_switcher::playing::beat::{Beat, Settings};

/// Seconds between two looks for the tempo.
const LOOK: f64 = 1.0;

/// How long the music player counts as heard after its song: songs that follow each other do not leave the scenes without it
/// in between.
const MUSIC_GOES_ON: Duration = Duration::from_secs(3);

/// For audio::select. Without an input chosen, what the music player plays while it plays (`hears_music`): one sound for
/// everything that listens.
fn spec(s: &Settings, hears_music: bool) -> Option<String> {
    match (s.input.as_str(), s.channels.as_str()) {
        ("", _) if hears_music => Some(Settings::MUSIC_PLAYER.to_string()),
        ("", _) => None,
        (d, "") => Some(d.to_string()),
        (d, c) => Some(format!("{}:{}", d, c)),
    }
}

/// Listens until dropped.
pub struct Listener {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take().filter(|t| t.is_finished()) {
            let _ = t.join();
        }
    }
}

/// Starts listening to the input `beat`'s settings choose.
pub fn listen(beat: Arc<Beat>) -> Listener {
    let stop = Arc::new(AtomicBool::new(false));
    let st = stop.clone();
    let (tx, rx) = sync_channel(1);
    let b = beat.clone();
    // (it ends with the listener, whose sounds stop coming)
    let _ = std::thread::Builder::new().name("beat finder".into()).spawn(move || find(&b, rx));
    let thread = std::thread::Builder::new().name("beat".into()).spawn(move || run(&beat, &st, tx)).ok();
    Listener { stop, thread }
}

/// Sound to look for the beat in: the samples, their rate, when the newest came.
type Heard = (Vec<f32>, f64, f64);

/// Looks for the beat in what `listen` hands over (a thread of its own: the levels must not wait for it).
fn find(beat: &Beat, sounds: Receiver<Heard>) {
    let net = match Net::new() {
        Ok(n) => n,
        Err(e) => {
            eprintln!("{}", e);
            beat.failed(e);
            return;
        }
    };
    for (sound, rate, at) in sounds {
        beat.found(net.estimate(&sound, rate, beat.known_bpm()), at);
    }
}

fn run(beat: &Beat, stop: &AtomicBool, sounds: SyncSender<Heard>) {
    // the last seconds
    let mut memory: VecDeque<f32> = VecDeque::new();
    let mut open: Option<String> = None;
    let mut input: Option<Arc<audio::AudioIn>> = None;
    let mut again = Instant::now();
    let mut levels = Levels::new(48000.0);
    let (mut auto_gain, mut meter) = (AutoGain::default(), Meter::default());
    let (mut heard, mut asked) = (0, Instant::now());
    // when there was something to hear
    let mut sound = Instant::now();
    let mut music_heard: Option<Instant> = None;
    // the music player as an input
    let mut music = beat.music_sound(Feed::RATE).map(|sound| (sound, Feed::new(Settings::MUSIC_PLAYER)));
    while !stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(5));
        if let Some((sound, feed)) = &mut music {
            feed.write(&sound.next());
        }
        let (settings, look) = beat.wanted();
        if look {
            beat.set_devices(audio::devices());
        }
        if beat.hears_music() {
            music_heard = Some(Instant::now());
        }
        let want = spec(&settings, music_heard.is_some_and(|at| at.elapsed() < MUSIC_GOES_ON));
        if want != open || (want.is_some() && input.is_none() && Instant::now() >= again) {
            let r = audio::select(want.as_deref());
            beat.opened(r.as_ref().err().cloned());
            sound = Instant::now();
            input = r.ok().flatten();
            open = want;
            again = Instant::now() + Duration::from_secs(3);
            levels = Levels::new(input.as_ref().map_or(48000.0, |i| i.sample_rate()));
            heard = input.as_ref().map_or(0, |i| i.delivered());
            memory.clear();
            (auto_gain, meter) = (AutoGain::default(), Meter::default());
        }
        let Some(i) = &input else {
            audio::set_level(settings.level);
            continue;
        };
        if i.sample_rate() != levels.rate() {
            levels = Levels::new(i.sample_rate());
            memory.clear();
        }
        let (samples, now) = i.since(heard);
        heard = now;
        auto_gain.push(&samples, levels.rate());
        let gain = if settings.auto_level { auto_gain.decibels() } else { 0.0 };
        audio::set_level(gain + settings.level);
        meter.push(&samples, levels.rate(), gain + settings.level);
        beat.loud(Loudness { peak: meter.decibels(), clipping: meter.clipping(), gain });
        let before = levels.hits();
        levels.push(&samples, settings.attack, settings.release);
        if samples.iter().any(|s| s.abs() > 0.001) {
            sound = Instant::now();
        }
        memory.extend(&samples);
        let most = (MEMORY * levels.rate()) as usize;
        memory.drain(..memory.len().saturating_sub(most));
        let now = beat.time();
        // (the bands are evened out always; the level corrects them when it corrects the scenes' sound too)
        let correction = if settings.auto_level { 10f64.powf(settings.level / 20.0) as f32 } else { 1.0 };
        beat.heard(levels.bands().map(|band| (band * correction).min(1.0)), sound.elapsed() > Duration::from_secs(2), std::array::from_fn(|k| levels.hits()[k] - before[k]));
        if asked.elapsed().as_secs_f64() >= LOOK {
            asked = Instant::now();
            // (still at the last one: the next second)
            let _ = sounds.try_send((memory.iter().copied().collect(), levels.rate(), now));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laterna_core::show::state::SoundSettings;

    #[test]
    fn the_input_by_name_and_channels() {
        let s = Settings::default().with(&SoundSettings { input: Some("Mic".into()), channels: Some("1-2".into()), ..Default::default() });
        assert_eq!(spec(&s, true).as_deref(), Some("Mic:1-2"));
        assert_eq!(spec(&Settings::default(), false), None);
        assert_eq!(spec(&Settings::default(), true).as_deref(), Some(Settings::MUSIC_PLAYER), "the music while it plays");
    }
}
