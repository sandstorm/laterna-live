//! `Player`: keeps the sound devices open and their queues filled. The show's sound (PA: the playing timelines, the music player, the
//! test sound) goes to the device of the first PA output, at the moment it is heard; the monitor's (the timeline open in an editor,
//! while it plays and while its playhead is moved by hand: `scrub`) to the device of the first monitor output, with no delay. That is
//! one device or two. A device that is not there, or goes, is opened again every two seconds; the show goes on without it.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_base_media::audio::{Speaker, Speakers};
use laterna_core::show::show_seconds::ShowSeconds;
use laterna_core::show::ids::SceneId;
use laterna_core::api::song_view::{SongFacts, SongOwner};
use laterna_core::show::state::{Music, SoundOutput, SoundOutputs, SoundRole};
use laterna_core::show::timeline::Song;

use crate::playing::music::MusicRun;
use crate::playing::timelines::{LiveTimeline, Transport};
use super::SoundParts;
use super::playback::{Playback, SongRun, Wanted};
use super::scrub::{Scrub, ScrubMark, FOLLOW};
use crate::playing::ShowTime;
use super::status::Scrubbed;
use super::tape::{DcBlock, Tape, TapeSong};
use super::click::Clicks;
use super::test_sound::TestSound;
use super::voice::{Gains, BLOCK};

/// Seconds of sound that wait in a device's queue: what a busy computer may be late by (owner 2026-12-22: shorter, 60 ms
/// was more than needed; filled every 5 ms).
const QUEUED: f64 = 0.03;
/// The queue of a device that has only monitor outputs: the scrub follows the hand, so its lag is heard; a dropout there only
/// the operator hears (owner 2026-12-22: shorter). Four blocks of 48 kHz, filled every 5 ms.
const QUEUED_MONITOR: f64 = 0.022;
/// How often the queues are filled.
const EVERY: Duration = Duration::from_millis(5);
/// Between two tries to open a device.
const RETRY: Duration = Duration::from_secs(2);

pub(super) struct Player {
    show: SoundParts,
    speakers: Arc<dyn Speakers>,
    epoch: Instant,
    /// one device, or the show's and the monitor's
    open: Vec<Open>,
    /// why a device did not open, and when that was
    failed: Vec<(DeviceNeed, String, Instant)>,
    /// the test sound that is heard now
    test: Option<TestSound>,
    /// the delay test's clicks still to be heard
    clicks: Clicks,
    monitor: Monitor,
}

/// A device the outputs name, and how many of its channels they use.
#[derive(Clone, PartialEq, Debug)]
struct DeviceNeed {
    device: String,
    channels: usize,
}

/// The device the show's sound goes to, and the monitor's (None: no output of that role).
struct Devices {
    pa: Option<String>,
    monitor: Option<String>,
}

struct Open {
    need: DeviceNeed,
    speaker: Box<dyn Speaker>,
    /// the show's songs on it
    pa: Playback,
    /// the monitored timeline while it plays
    monitor: Playback,
    /// the scrub's sound
    dc: DcBlock,
}

/// The timeline the monitor follows, and its playhead moved by hand.
#[derive(Default)]
struct Monitor {
    scene: Option<SceneId>,
    scrub: Scrub,
}

impl Devices {
    /// All of a role goes to one device: its first output's.
    fn of(outputs: &SoundOutputs) -> Devices {
        let first = |role| outputs.of_role(role).next().map(|output| output.device.clone());
        Devices { pa: first(SoundRole::Pa), monitor: first(SoundRole::Monitor) }
    }

    fn of_role(&self, role: SoundRole) -> Option<&String> {
        match role {
            SoundRole::Pa => self.pa.as_ref(),
            SoundRole::Monitor => self.monitor.as_ref(),
        }
    }

    /// The devices to keep open: the show's while `pa` has something to hear, the monitor's while `monitor` has; one for both if
    /// they are the same. Each with the channels of all its outputs, so that it stays open when the other role has nothing.
    fn needs(&self, outputs: &SoundOutputs, pa: bool, monitor: bool) -> Vec<DeviceNeed> {
        let mut devices: Vec<&String> = [self.pa.as_ref().filter(|_| pa), self.monitor.as_ref().filter(|_| monitor)].into_iter().flatten().collect();
        devices.dedup();
        let channels = |device: &String| {
            let on = outputs.outputs.iter().filter(|output| output.device == *device && self.of_role(output.role) == Some(device));
            on.map(|output| output.channel as usize).max().unwrap_or(1)
        };
        devices.into_iter().map(|device| DeviceNeed { device: device.clone(), channels: channels(device) }).collect()
    }
}

impl Monitor {
    /// What the editors said since the last time; `epoch`: the sound's clock.
    fn hear(&mut self, (scene, scrubbed): (Option<SceneId>, Vec<Scrubbed>), epoch: Instant) {
        if self.scene != scene {
            self.scene = scene;
            self.scrub.reset();
        }
        for said in scrubbed {
            let arrived = said.arrived.saturating_duration_since(epoch).as_secs_f64();
            self.scrub.mark(ScrubMark { at: said.at, moment: said.moment, arrived });
        }
    }

    /// The timeline it follows, if that has songs.
    fn timeline<'a>(&self, timelines: &'a BTreeMap<SceneId, LiveTimeline>) -> Option<(SceneId, &'a LiveTimeline)> {
        let scene = self.scene.as_ref()?;
        timelines.get(scene).filter(|live| !live.timeline.songs.is_empty()).map(|live| (scene.clone(), live))
    }
}

impl Player {
    pub(super) fn new(show: SoundParts, speakers: Arc<dyn Speakers>) -> Player {
        Player { show, speakers, epoch: Instant::now(), open: vec![], failed: vec![], test: None, clicks: Clicks::default(), monitor: Monitor::default() }
    }

    pub(super) fn run(mut self, stop: &AtomicBool) {
        let mut time = ShowTime::new(self.epoch);
        while !stop.load(Ordering::Relaxed) {
            if let Some((tick, at)) = self.show.playing.timelines.last_tick() {
                let now = Instant::now();
                self.step(time.at(now, tick, at), now);
            }
            std::thread::sleep(EVERY);
        }
    }

    /// The show clock is at `show_now` seconds.
    fn step(&mut self, show_now: ShowSeconds, now: Instant) {
        let state = self.show.state.shared();
        let (outputs, music) = (state.sound(), state.music());
        let timelines = self.show.playing.timelines.all();
        if let Some(output) = self.show.sound.take_test() {
            self.test = Some(TestSound::new(output, show_now));
        }
        self.test.take_if(|test| test.is_over(show_now, outputs.delay / 1000.0));
        self.clicks.add(self.show.sound.take_clicks());
        self.clicks.forget_heard(show_now, outputs.delay / 1000.0);
        self.monitor.hear(self.show.sound.take_monitor(), self.epoch);
        let devices = Devices::of(&outputs);
        // (nothing to be heard, no device: another program may want it)
        let pa = self.test.is_some() || self.clicks.any() || !music.songs().is_empty() || timelines.values().any(|live| !live.timeline.songs.is_empty());
        let monitor = self.monitor.timeline(&timelines).is_some();
        self.keep_open(devices.needs(&outputs, pa, monitor), now);
        let sound_now = now.saturating_duration_since(self.epoch).as_secs_f64();
        let Player { show, open, test, clicks, monitor: monitored, .. } = self;
        for open in open.iter_mut() {
            let (is_pa, is_monitor) = (devices.pa.as_ref() == Some(&open.need.device), devices.monitor.as_ref() == Some(&open.need.device));
            let queued = if is_pa { QUEUED } else { QUEUED_MONITOR };
            while open.speaker.queued() < queued {
                let mut block = vec![0.0; BLOCK * open.speaker.channels()];
                if is_pa {
                    add(&mut block, &pa_block(show, &timelines, &outputs, music, (test, clicks), open, show_now));
                }
                if is_monitor {
                    add(&mut block, &monitor_block(show, monitored, &timelines, &outputs, open, (show_now, sound_now), queued));
                }
                open.speaker.write(&block);
            }
        }
        let warnings = if pa || monitor { self.warnings(&outputs, &devices) } else { vec![] };
        let names: Vec<String> = self.open.iter().map(|open| open.speaker.what()).collect();
        self.show.sound.set((!names.is_empty()).then(|| names.join(" · ")), warnings);
    }

    /// The devices `needs` are open, those that can be; the others are let go.
    fn keep_open(&mut self, needs: Vec<DeviceNeed>, now: Instant) {
        self.open.retain(|open| needs.contains(&open.need) && !open.speaker.failed());
        self.failed.retain(|(failed, ..)| needs.contains(failed));
        for need in needs {
            let tried = |(failed, _, at): &(DeviceNeed, String, Instant)| *failed == need && now.saturating_duration_since(*at) < RETRY;
            if self.open.iter().any(|open| open.need == need) || self.failed.iter().any(tried) {
                continue;
            }
            self.failed.retain(|(failed, ..)| *failed != need);
            match self.speakers.open(&need.device, need.channels) {
                Ok(speaker) => self.open.push(Open::new(need, speaker)),
                Err(e) => self.failed.push((need, e, now)),
            }
        }
    }

    /// What is not heard, and why.
    fn warnings(&self, outputs: &SoundOutputs, devices: &Devices) -> Vec<String> {
        let failed = self.failed.iter().map(|(_, error, _)| format!("no sound: {}", error));
        let silent = outputs.outputs.iter().filter_map(|output| self.why_silent(output, outputs, devices));
        failed.chain(silent).collect()
    }

    fn why_silent(&self, output: &SoundOutput, outputs: &SoundOutputs, devices: &Devices) -> Option<String> {
        let device = |name: &str| if name.is_empty() { "the system's output".to_string() } else { name.to_string() };
        if devices.of_role(output.role) != Some(&output.device) {
            let first = outputs.of_role(output.role).next()?;
            let what = if output.role == SoundRole::Monitor { "the monitor goes to one device" } else { "all sound goes to one device" };
            return Some(format!("\"{}\" is silent: {}, that of \"{}\" ({})", output.name, what, first.name, device(&first.device)));
        }
        let channels = self.open.iter().find(|open| open.need.device == output.device)?.speaker.channels();
        (output.channel as usize > channels).then(|| format!("\"{}\" is silent: {} has {} channels, not {}", output.name, device(&output.device), channels, output.channel))
    }
}

impl Open {
    fn new(need: DeviceNeed, speaker: Box<dyn Speaker>) -> Open {
        let (rate, channels) = (speaker.rate(), speaker.channels());
        Open { need, speaker, pa: Playback::new(rate, channels), monitor: Playback::new(rate, channels), dc: DcBlock::new(channels) }
    }
}

fn add(block: &mut [f32], sound: &[f32]) {
    for (sample, more) in block.iter_mut().zip(sound) {
        *sample += more;
    }
}

/// The show's next block on `open`: the playing timelines, the music player, the test sound, the delay test's clicks.
fn pa_block(show: &SoundParts, timelines: &BTreeMap<SceneId, LiveTimeline>, outputs: &SoundOutputs, music: &Music, (test, clicks): (&mut Option<TestSound>, &Clicks), open: &mut Open, show_now: ShowSeconds) -> Vec<f32> {
    // (what is for the show clock's `heard_at` is heard `delay` after it: so a click and its flash, planned for the same frame, meet
    // on the wall once the delay is right)
    let heard_at = show_now + open.speaker.ahead() - outputs.delay / 1000.0;
    let mut wanted = wanted(show, timelines.iter(), |song, channels| gains(song, channels, outputs, open), open, heard_at);
    wanted.extend(wanted_music(show, music, outputs, open, heard_at));
    wanted.extend(test.as_mut().map(|test| test_block(test, outputs, open, heard_at)));
    let everywhere = output_gains(&outputs.of_role(SoundRole::Pa).collect::<Vec<_>>(), open);
    wanted.extend(clicks.wanted(heard_at, open.pa.block(), &everywhere));
    open.pa.render(wanted)
}

/// The monitor's next block on `open`: the timeline it follows while that plays, else its scrub. `now`: the show clock's seconds and
/// the sound's.
fn monitor_block(show: &SoundParts, monitor: &mut Monitor, timelines: &BTreeMap<SceneId, LiveTimeline>, outputs: &SoundOutputs, open: &mut Open, now: (ShowSeconds, f64), queued: f64) -> Vec<f32> {
    let to: Vec<&SoundOutput> = outputs.of_role(SoundRole::Monitor).collect();
    let followed = monitor.timeline(timelines);
    let playing = followed.as_ref().is_some_and(|(_, live)| live.transport.playing());
    // (no delay: it goes with the editor's playhead, not with the wall)
    let heard_at = now.0 + open.speaker.ahead();
    let heard = followed.as_ref().filter(|_| playing).map(|(scene, live)| (scene, *live));
    let wanted = wanted(show, heard.into_iter(), |_, channels| paired_gains(channels, &to, open), open, heard_at);
    let mut block = open.monitor.render(wanted);
    // (while it plays the tape stands)
    if playing {
        monitor.scrub.reset();
    }
    let Some((scene, live)) = followed.filter(|_| !playing && !monitor.scrub.is_silent()) else { return block };
    let near = now.1 + open.speaker.queued() - queued - FOLLOW;
    let stretches = monitor.scrub.advance(near, open.monitor.block());
    let tape = Tape { songs: live.timeline.songs.iter().filter_map(|song| tape_song(show, &scene, song, &to, open)).collect() };
    let mut scrubbed = tape.read(&stretches, BLOCK, open.speaker.channels());
    open.dc.filter(&mut scrubbed);
    add(&mut block, &scrubbed);
    block
}

fn tape_song(show: &SoundParts, scene: &SceneId, song: &Song, to: &[&SoundOutput], open: &Open) -> Option<TapeSong> {
    let sound = show.playing.songs.sound(scene, song)?;
    let gains = paired_gains(sound.channels(), to, open);
    Some(TapeSong { start: song.start, end: song.end(), from: song.from, sound, gains })
}

/// The songs of `timelines` heard in the next block, which begins when the show clock is at `heard_at`; `gains` says where a song with
/// so many channels goes.
fn wanted<'a>(show: &SoundParts, timelines: impl Iterator<Item = (&'a SceneId, &'a LiveTimeline)>, gains: impl Fn(&Song, usize) -> Gains, open: &Open, heard_at: ShowSeconds) -> Vec<Wanted> {
    let block = open.pa.block();
    let song = |(scene, live): (&SceneId, &LiveTimeline)| {
        let Transport::Playing { start, from, .. } = live.transport else { return None };
        let position = heard_at - start;
        // (one that begins within the block begins there: silence is before its first sample)
        let sounds = |song: &&Song| song.start.max(from) < position + block && position < song.end();
        let song = live.timeline.songs.iter().rfind(sounds)?;
        let sound = show.playing.songs.sound(scene, song)?;
        let run = SongRun { owner: Some(SongOwner::Timeline(scene.clone())), song: song.id.0, file: song.file.clone(), origin: start + song.start - song.from };
        let level = live.transport.level(heard_at + block);
        let gains = gains(song, sound.channels()).into_iter().map(|gain| gain * level).collect();
        Some(Wanted { run, at: position - song.start + song.from, sound, gains })
    };
    timelines.filter_map(song).collect()
}

/// The music player's songs heard in the next block: one, or two that cross.
fn wanted_music(show: &SoundParts, music: &Music, outputs: &SoundOutputs, open: &Open, heard_at: ShowSeconds) -> Vec<Wanted> {
    let block = open.pa.block();
    let to: Vec<&SoundOutput> = music.outputs(outputs).into_iter().filter_map(|id| outputs.find(id)).collect();
    let wanted = |run: &MusicRun| {
        let file = show.playing.songs.music(&run.file)?;
        let loudness = file.facts().filter(|_| music.match_loudness()).map_or(1.0, match_factor);
        let level = volume_factor(music.volume()) * loudness * run.level(heard_at + block);
        let sound = file.sound?;
        let gains = paired_gains(sound.channels(), &to, open).into_iter().map(|gain| gain * level).collect();
        let song = SongRun { owner: Some(SongOwner::Music), song: run.song.0, file: run.file.clone(), origin: run.origin };
        Some(Wanted { run: song, at: heard_at - run.origin, sound, gains })
    };
    let sounds = |run: &&MusicRun| run.begins() < heard_at + block && heard_at < run.end();
    show.playing.music.now().runs.iter().filter(sounds).filter_map(wanted).collect()
}

/// What the slider at `volume` (0..1) multiplies a sample with: even steps for the ear.
fn volume_factor(volume: f64) -> f32 {
    volume.powi(2) as f32
}

/// What brings a song to the loudness of the others.
fn match_factor(facts: &SongFacts) -> f32 {
    facts.loudness.map_or(1.0, |loudness| 10f64.powf(loudness.match_gain() / 20.0) as f32)
}

/// How loud each of the song's channels is on each of the device's when it goes to `outputs` (the music player's, the monitor's): a
/// pair of outputs has left and right, as has every further pair; one output alone has both. A third channel (a click) is not music.
fn paired_gains(song_channels: usize, outputs: &[&SoundOutput], open: &Open) -> Gains {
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

/// The test sound's next block (never on a monitor).
fn test_block(test: &mut TestSound, outputs: &SoundOutputs, open: &Open, heard_at: ShowSeconds) -> Wanted {
    let origin = test.began(heard_at);
    let run = SongRun { owner: None, song: test.output.0, file: "test sound".into(), origin };
    let to = outputs.find_pa(test.output).map(|output| output_gains(&[output], open)).unwrap_or_else(|| output_gains(&[], open));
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
