//! `Player`: keeps the sound device open and its queue filled with what the playing timelines and the music player have at
//! the moment it is heard. A device that is not there, or goes, is opened again every two seconds; the show goes on without it.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_base_media::audio::{Speaker, Speakers};
use laterna_core::api::command::SceneId;
use laterna_core::api::song_view::{SongFacts, SongOwner};
use laterna_core::show::state::{Music, SoundOutput, SoundOutputs};
use laterna_core::show::timeline::Song;

use crate::show::music::MusicRun;
use crate::show::timelines::{LiveTimeline, Transport};
use crate::show::Show;
use super::playback::{Playback, SongRun, Wanted};
use super::show_time::ShowTime;
use super::test_sound::TestSound;
use super::voice::Gains;

/// Seconds of sound that wait in the device's queue: what a busy computer may be late by.
const QUEUED: f64 = 0.06;
/// How often the queue is filled.
const EVERY: Duration = Duration::from_millis(5);
/// Between two tries to open a device.
const RETRY: Duration = Duration::from_secs(2);

pub(super) struct Player {
    show: Show,
    speakers: Arc<dyn Speakers>,
    epoch: Instant,
    open: Option<Open>,
    /// why the device did not open, and when that was
    failed: Option<(DeviceNeed, String, Instant)>,
    /// the test sound that is heard now
    test: Option<TestSound>,
}

/// The device the outputs name, and how many of its channels they use.
#[derive(Clone, PartialEq, Debug)]
struct DeviceNeed {
    device: String,
    channels: usize,
}

struct Open {
    need: DeviceNeed,
    speaker: Box<dyn Speaker>,
    playback: Playback,
}

impl DeviceNeed {
    /// All sound goes to one device: the first output's.
    fn of(outputs: &SoundOutputs) -> Option<DeviceNeed> {
        let device = outputs.outputs.first()?.device.clone();
        let channels = outputs.outputs.iter().filter(|output| output.device == device).map(|output| output.channel as usize).max()?;
        Some(DeviceNeed { device, channels })
    }
}

impl Player {
    pub(super) fn new(show: Show, speakers: Arc<dyn Speakers>) -> Player {
        Player { show, speakers, epoch: Instant::now(), open: None, failed: None, test: None }
    }

    pub(super) fn run(mut self, stop: &AtomicBool) {
        let mut time = ShowTime::new(self.epoch);
        while !stop.load(Ordering::Relaxed) {
            if let Some((tick, at)) = self.show.timelines.last_tick() {
                let now = Instant::now();
                self.step(time.at(now, tick, at), now);
            }
            std::thread::sleep(EVERY);
        }
    }

    /// The show clock is at `show_now` seconds.
    fn step(&mut self, show_now: f64, now: Instant) {
        let state = self.show.state.shared();
        let (outputs, music) = (state.sound(), state.music());
        let timelines = self.show.timelines.all();
        if let Some(output) = self.show.sound.take_test() {
            self.test = Some(TestSound::new(output, show_now));
        }
        self.test.take_if(|test| test.is_over(show_now, outputs.delay / 1000.0));
        // (nothing to be heard, no device: another program may want it)
        let sounds = self.test.is_some() || !music.songs().is_empty() || timelines.values().any(|live| !live.timeline.songs.is_empty());
        self.keep_open(DeviceNeed::of(&outputs).filter(|_| sounds), now);
        if let Some(open) = &mut self.open {
            while open.speaker.queued() < QUEUED {
                let heard_at = show_now + open.speaker.ahead() - outputs.delay / 1000.0;
                let mut wanted = wanted(&self.show, &timelines, &outputs, open, heard_at);
                wanted.extend(wanted_music(&self.show, music, &outputs, open, heard_at));
                wanted.extend(self.test.as_mut().map(|test| test_block(test, &outputs, open, heard_at)));
                let block = open.playback.render(wanted);
                open.speaker.write(&block);
            }
        }
        let warnings = if sounds { self.warnings(&outputs) } else { vec![] };
        self.show.sound.set(self.open.as_ref().map(|open| open.speaker.what()), warnings);
    }

    /// The device `need` is open, if it can be.
    fn keep_open(&mut self, need: Option<DeviceNeed>, now: Instant) {
        if self.open.as_ref().is_some_and(|open| Some(&open.need) != need.as_ref() || open.speaker.failed()) {
            self.open = None;
        }
        let Some(need) = need.filter(|_| self.open.is_none()) else { return };
        if self.failed.as_ref().is_some_and(|(failed, _, at)| *failed == need && now.saturating_duration_since(*at) < RETRY) {
            return;
        }
        match self.speakers.open(&need.device, need.channels) {
            Ok(speaker) => {
                let playback = Playback::new(speaker.rate(), speaker.channels());
                (self.open, self.failed) = (Some(Open { need, speaker, playback }), None);
            }
            Err(e) => self.failed = Some((need, e, now)),
        }
    }

    /// What is not heard, and why.
    fn warnings(&self, outputs: &SoundOutputs) -> Vec<String> {
        let failed = self.failed.iter().map(|(_, error, _)| format!("no sound: {}", error));
        let silent = outputs.outputs.iter().filter_map(|output| self.why_silent(output, outputs));
        failed.chain(silent).collect()
    }

    fn why_silent(&self, output: &SoundOutput, outputs: &SoundOutputs) -> Option<String> {
        let device = |name: &str| if name.is_empty() { "the system's output".to_string() } else { name.to_string() };
        let first = outputs.outputs.first()?;
        if output.device != first.device {
            return Some(format!("\"{}\" is silent: all sound goes to one device, that of \"{}\" ({})", output.name, first.name, device(&first.device)));
        }
        let channels = self.open.as_ref()?.speaker.channels();
        (output.channel as usize > channels).then(|| format!("\"{}\" is silent: {} has {} channels, not {}", output.name, device(&output.device), channels, output.channel))
    }
}

/// The songs heard in the next block, which begins when the show clock is at `heard_at`.
fn wanted(show: &Show, timelines: &BTreeMap<SceneId, LiveTimeline>, outputs: &SoundOutputs, open: &Open, heard_at: f64) -> Vec<Wanted> {
    let block = open.playback.block();
    let song = |(scene, live): (&SceneId, &LiveTimeline)| {
        let Transport::Playing { start, from, .. } = live.transport else { return None };
        let position = heard_at - start;
        // (one that begins within the block begins there: silence is before its first sample)
        let sounds = |song: &&Song| song.start.max(from) < position + block && position < song.end();
        let song = live.timeline.songs.iter().rfind(sounds)?;
        let sound = show.songs.sound(scene, song)?;
        let run = SongRun { owner: Some(SongOwner::Timeline(scene.clone())), song: song.id.0, file: song.file.clone(), origin: start + song.start - song.from };
        let level = live.transport.level(heard_at + block);
        let gains = gains(song, sound.channels(), outputs, open).into_iter().map(|gain| gain * level).collect();
        Some(Wanted { run, at: position - song.start + song.from, sound, gains })
    };
    timelines.iter().filter_map(song).collect()
}

/// The music player's songs heard in the next block: one, or two that cross.
fn wanted_music(show: &Show, music: &Music, outputs: &SoundOutputs, open: &Open, heard_at: f64) -> Vec<Wanted> {
    let block = open.playback.block();
    let to: Vec<&SoundOutput> = music.outputs(outputs).into_iter().filter_map(|id| outputs.find(id)).collect();
    let wanted = |run: &MusicRun| {
        let file = show.songs.music(&run.file)?;
        let loudness = file.facts().filter(|_| music.match_loudness()).map_or(1.0, match_factor);
        let level = volume_factor(music.volume()) * loudness * run.level(heard_at + block);
        let sound = file.sound?;
        let gains = music_gains(sound.channels(), &to, open).into_iter().map(|gain| gain * level).collect();
        let song = SongRun { owner: Some(SongOwner::Music), song: run.song.0, file: run.file.clone(), origin: run.origin };
        Some(Wanted { run: song, at: heard_at - run.origin, sound, gains })
    };
    let sounds = |run: &&MusicRun| run.begins() < heard_at + block && heard_at < run.end();
    show.music.now().runs.iter().filter(sounds).filter_map(wanted).collect()
}

/// What the slider at `volume` (0..1) multiplies a sample with: even steps for the ear.
fn volume_factor(volume: f64) -> f32 {
    volume.powi(2) as f32
}

/// What brings a song to the loudness of the others.
fn match_factor(facts: &SongFacts) -> f32 {
    facts.loudness.map_or(1.0, |loudness| 10f64.powf(loudness.match_gain() / 20.0) as f32)
}

/// How loud each of the song's channels is on each of the device's: a pair of outputs has left and right, as has every
/// further pair; one output alone has both. A third channel (a click) is not music.
fn music_gains(song_channels: usize, outputs: &[&SoundOutput], open: &Open) -> Gains {
    let sides = song_channels.min(2);
    let of_channel = |channel: usize| {
        if channel >= sides {
            return output_gains(&[], open);
        }
        if let [only] = outputs {
            return output_gains(&[*only], open).into_iter().map(|gain| gain / sides as f32).collect();
        }
        output_gains(&outputs.iter().skip(channel).step_by(sides).copied().collect::<Vec<_>>(), open)
    };
    (0..song_channels).flat_map(of_channel).collect()
}

/// The test sound's next block.
fn test_block(test: &mut TestSound, outputs: &SoundOutputs, open: &Open, heard_at: f64) -> Wanted {
    let origin = test.began(heard_at);
    let run = SongRun { owner: None, song: test.output.0, file: "test sound".into(), origin };
    let to = outputs.find(test.output).map(|output| output_gains(&[output], open)).unwrap_or_else(|| output_gains(&[], open));
    Wanted { run, sound: test.sound.clone(), at: heard_at - origin, gains: to }
}

/// How loud each of the song's channels is on each of the device's; an output the device does not have is heard nowhere.
fn gains(song: &Song, song_channels: usize, outputs: &SoundOutputs, open: &Open) -> Gains {
    let of_channel = |ids: &Vec<_>| output_gains(&ids.iter().filter_map(|id| outputs.find(*id)).collect::<Vec<_>>(), open);
    outputs.of(song_channels, song.outputs.as_ref()).iter().flat_map(of_channel).collect()
}

/// How loud one channel that is heard on `outputs` is on each of the device's.
fn output_gains(outputs: &[&SoundOutput], open: &Open) -> Gains {
    let mut gains = vec![0.0; open.speaker.channels()];
    for output in outputs.iter().filter(|output| output.device == open.need.device) {
        if let Some(gain) = gains.get_mut(output.channel as usize - 1) {
            *gain += output.gain();
        }
    }
    gains
}

#[cfg(test)]
#[path = "player_tests.rs"]
mod tests;
