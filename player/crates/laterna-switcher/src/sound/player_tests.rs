//! Songs of a timeline on a device that is not there: what is heard when.

use std::path::PathBuf;

use laterna_base_media::audio::SoundFile;
use laterna_core::api::song_view::{SongFileState, SongLoudness, SongTempo};
use laterna_show_types::sound::SoundOutputId;
use laterna_show_music::{CROSSFADE, Leaves, MusicSongId, PlayingMusic, SoundRole};
use laterna_show_timeline::Timeline;
use laterna_core::show::state::SettingsCommand;
use laterna_core::testing::capture_log;
use parking_lot::Mutex;
use serde_json::json;

use super::*;
use crate::playing::songs::{SongPlace, Songs};
use laterna_show_timeline::FADE_OUT;
use crate::testing::TestShow;
use crate::testing::timeline_show;

const RATE: f64 = 48000.0;

/// A device of `channels` channels called Fireface, and headphones of two called Phones.
struct Fake {
    channels: usize,
    state: Arc<Mutex<State>>,
    phones: Arc<Mutex<State>>,
}

#[derive(Default)]
struct State {
    /// everything written, frame after frame
    written: Vec<f32>,
    /// frames that are heard already
    heard: f64,
    unplugged: bool,
    opened: usize,
}

struct FakeSpeaker {
    name: String,
    channels: usize,
    state: Arc<Mutex<State>>,
}

impl Speakers for Fake {
    fn list(&self) -> Vec<(String, u16)> {
        vec![("Fireface".into(), self.channels as u16), ("Phones".into(), 2)]
    }
    fn open(&self, name: &str, _channels: usize) -> Result<Box<dyn Speaker>, String> {
        let (state, channels) = match name {
            "Fireface" => (&self.state, self.channels),
            "Phones" => (&self.phones, 2),
            _ => return Err(format!("\"{name}\" is not there")),
        };
        let mut opened = state.lock();
        if opened.unplugged {
            return Err(format!("\"{name}\" is not there"));
        }
        opened.opened += 1;
        Ok(Box::new(FakeSpeaker { name: name.into(), channels, state: state.clone() }))
    }
}

impl Speaker for FakeSpeaker {
    fn what(&self) -> String {
        self.name.clone()
    }
    fn rate(&self) -> f64 {
        RATE
    }
    fn channels(&self) -> usize {
        self.channels
    }
    fn ahead(&self) -> f64 {
        self.queued()
    }
    fn queued(&self) -> f64 {
        let state = self.state.lock();
        // (as a device does, it takes blocks of 10 ms)
        ((state.written.len() / self.channels) as f64 - (state.heard / 480.0).floor() * 480.0) / RATE
    }
    fn write(&mut self, samples: &[f32]) {
        self.state.lock().written.extend_from_slice(samples);
    }
    fn failed(&self) -> bool {
        self.state.lock().unplugged
    }
}

/// A show whose timeline is heard on a fake device; its clock is set by hand.
struct Stage {
    show: TestShow,
    player: Player,
    state: Arc<Mutex<State>>,
    phones: Arc<Mutex<State>>,
    channels: usize,
    /// the device's clock runs this part too fast
    off: f64,
    now: f64,
    epoch: Instant,
}

const SCENE: &str = "video/02-timeline";

impl Stage {
    /// `outputs`: the device's channels they are on.
    fn new(channels: usize, off: f64, outputs: &[u16]) -> Stage {
        capture_log();
        let show = timeline_show();
        let output = |(i, channel): (usize, &u16)| json!({"id": i + 1, "name": format!("out {}", i + 1), "device": "Fireface", "channel": channel});
        let outputs = json!({"outputs": outputs.iter().enumerate().map(output).collect::<Vec<_>>()});
        show.state.command(SettingsCommand::SetSoundOutputs { outputs: serde_json::from_value(outputs).unwrap() }).unwrap();
        let (state, phones) = (Arc::new(Mutex::new(State::default())), Arc::new(Mutex::new(State::default())));
        let player = Player::new(show.for_sound(), Arc::new(Fake { channels, state: state.clone(), phones: phones.clone() }));
        let epoch = player.epoch;
        Stage { show, player, state, phones, channels, off, now: 0.0, epoch }
    }

    /// The outputs `monitors` (numbers from 1) are monitors, on `device`.
    fn monitors(&self, monitors: &[usize], device: &str) {
        let mut sound = self.show.state.read(|state| state.sound());
        for k in monitors {
            (sound.outputs[k - 1].role, sound.outputs[k - 1].device) = (SoundRole::Monitor, device.into());
        }
        self.show.state.command(SettingsCommand::SetSoundOutputs { outputs: sound }).unwrap();
    }

    /// The page moves the playhead from `from` at `speed` for `seconds`, saying so every 20 ms, 4 ms late.
    fn scrub(&mut self, from: f64, speed: f64, seconds: f64) {
        let began = self.now;
        while self.now < began + seconds {
            let moment = self.now - 0.004;
            let arrived = self.epoch + Duration::from_secs_f64(self.now);
            self.show.sound.scrub(SceneId::from(SCENE), from + speed * (moment - began), moment, arrived);
            self.go_on(0.02);
        }
    }

    /// The timeline has this song from 10 s on, called a.wav.
    fn song(&self, sound: SoundFile, transport: Transport) {
        read(&self.show.songs, sound);
        self.transport(transport);
    }

    fn transport(&self, transport: Transport) {
        let songs = json!({"version": 1, "songs": [{"id": 1, "file": "a.wav", "start": 10.0, "from": 0.0, "length": 1000.0, "grid": {"bpm": 120.0, "first": 0.0}}]});
        let live = PlayingTimeline { timeline: Arc::new(Timeline::from_json(&songs).unwrap()), transport };
        self.show.timelines.set(Arc::new([(SceneId::from(SCENE), live)].into()));
    }

    /// The show goes on for `seconds`.
    fn go_on(&mut self, seconds: f64) {
        let until = self.now + seconds;
        while self.now < until {
            self.now += 0.005;
            self.state.lock().heard += 0.005 * RATE * (1.0 + self.off);
            self.phones.lock().heard += 0.005 * RATE;
            let now = self.epoch + Duration::from_secs_f64(self.now);
            self.player.step(ShowSeconds(self.now), now);
        }
    }

    /// Channel `channel` of what was written.
    fn channel(&self, channel: usize) -> Vec<f32> {
        self.state.lock().written.chunks_exact(self.channels).map(|frame| frame[channel]).collect()
    }

    /// The loudest sample on `channel` from the `from`-th frame on (of Phones, if `phones`).
    fn loudest(&self, channel: usize, from: usize, phones: bool) -> f32 {
        let (state, channels) = if phones { (&self.phones, 2) } else { (&self.state, self.channels) };
        state.lock().written.chunks_exact(channels).skip(from).fold(0.0f32, |loudest, frame| loudest.max(frame[channel].abs()))
    }

    fn frames(&self) -> usize {
        self.state.lock().written.len() / self.channels
    }

    /// The show's seconds at which the device plays its `frame`-th frame.
    fn moment(&self, frame: usize) -> f64 {
        frame as f64 / (RATE * (1.0 + self.off))
    }
}

/// The loader read a.wav: it is `sound`.
fn read(songs: &Songs, sound: SoundFile) {
    let owner = SongOwner::Timeline(SceneId::from(SCENE));
    songs.set_files([(owner.clone(), SongPlace::beside(PathBuf::from("/none/a.wav")).into_iter().collect())]);
    let key = (owner, "a.wav".to_string());
    let file = songs.files()[&key].clone();
    songs.change(&key, &file, |file| file.sound = Some(Arc::new(sound)));
}

/// A click on every whole second, `channels` channels of it, each half as loud as the one before.
fn clicks(seconds: usize, channels: usize) -> SoundFile {
    let frame = |i: usize| (0..channels).map(move |channel| if i % 48000 == 0 { 0.5f32.powi(channel as i32) } else { 0.0 });
    SoundFile::new(RATE, channels, (0..seconds * 48000).flat_map(frame).collect())
}

/// The frames with a click: the loudest of each group.
fn clicked(sound: &[f32], least: f32) -> Vec<usize> {
    let mut found: Vec<usize> = vec![];
    for (i, sample) in sound.iter().enumerate().filter(|(_, sample)| sample.abs() > least) {
        match found.last_mut() {
            Some(last) if i - *last < 100 => *last = if sample.abs() > sound[*last].abs() { i } else { *last },
            _ => found.push(i),
        }
    }
    found
}

/// Five minutes on a card 0.02 % too fast (12 ms a minute): every click is heard when the show clock says so.
#[test]
fn stays_with_the_show_clock() {
    let mut stage = Stage::new(3, 0.0002, &[1, 2, 3]);
    // (played from 9.5 s on, half a second before the song)
    stage.song(clicks(300, 3), Transport::play(9.5, ShowSeconds(0.0), 0.0));
    stage.go_on(290.0);
    let heard = clicked(&stage.channel(0), 0.3);
    assert!(heard.len() >= 288, "{} clicks", heard.len());
    for (n, frame) in heard.iter().enumerate() {
        // the n-th second of the song is at 10 + n of the timeline, 0.5 + n of the show
        let beside = stage.moment(*frame) - (0.5 + n as f64);
        assert!(beside.abs() < 0.012, "click {n}: {:.1} ms beside", beside * 1000.0);
    }
}

#[test]
fn three_channels_on_three_outputs() {
    let mut stage = Stage::new(8, 0.0, &[3, 4, 8]);
    stage.song(clicks(5, 3), Transport::play(10.0, ShowSeconds(0.0), 0.1));
    stage.go_on(3.0);
    // (a click between two of the device's samples is a little lower)
    for (channel, expected) in [(0, 0.0), (1, 0.0), (2, 1.0), (3, 0.5), (6, 0.0), (7, 0.25)] {
        let sound = stage.channel(channel);
        let loudest = sound[RATE as usize..].iter().fold(0.0f32, |loudest, sample| loudest.max(sample.abs()));
        assert!((loudest - expected).abs() <= 0.15 * expected, "channel {}: {loudest}, not {expected}", channel + 1);
    }
    assert_eq!(stage.show.sound.view().warnings, Vec::<String>::new());
    assert!(clicked(&stage.channel(2), 0.05)[0] < 5760, "the first sample of the song is there: Play waited for the device");
}

/// Two outputs on a device that has them, one that it does not have: heard nowhere, and said so.
#[test]
fn a_device_with_too_few_channels() {
    let mut stage = Stage::new(2, 0.0, &[1, 2, 3]);
    let third = SoundFile::new(RATE, 3, (0..48000 * 3).flat_map(|_| [0.0, 0.0, 1.0]).collect());
    stage.song(third, Transport::play(10.0, ShowSeconds(0.0), 0.1));
    stage.go_on(2.0);
    assert!(stage.state.lock().written.iter().all(|sample| *sample == 0.0), "not mixed into another channel");
    assert_eq!(stage.show.sound.view().warnings, ["\"out 3\" is silent: Fireface has 2 channels, not 3"]);
}

#[test]
fn stop_and_an_unplugged_device() {
    let mut stage = Stage::new(3, 0.0, &[1, 2, 3]);
    stage.song(SoundFile::new(RATE, 1, vec![0.5; 48000 * 60]), Transport::Stopped(12.0));
    stage.go_on(0.5);
    assert!(stage.channel(0).iter().all(|sample| *sample == 0.0), "it stands: silence");
    stage.transport(Transport::play(12.0, ShowSeconds(stage.now), 0.0));
    stage.go_on(1.0);
    let sound = |stage: &Stage, channel: usize| *stage.channel(channel).last().unwrap();
    assert!((sound(&stage, 0) - 0.5).abs() < 0.01 && (sound(&stage, 1) - 0.5).abs() < 0.01, "one channel: on the first two outputs");
    assert_eq!(sound(&stage, 2), 0.0);
    // unplugged: nothing waits, and it is heard again once the device is back
    stage.state.lock().unplugged = true;
    stage.go_on(3.0);
    let view = stage.show.sound.view();
    assert_eq!((view.open, view.warnings.len()), (None, 1), "{:?}", view.warnings);
    {
        let mut state = stage.state.lock();
        (state.unplugged, state.heard) = (false, 0.0);
        state.written.clear();
    }
    stage.go_on(3.0);
    assert!((sound(&stage, 0) - 0.5).abs() < 0.01 && stage.show.sound.view().warnings.is_empty());
    assert_eq!(stage.state.lock().opened, 2);
    stage.transport(Transport::Stopped(18.0));
    stage.go_on(0.2);
    assert_eq!(sound(&stage, 0), 0.0, "stopped");
}

/// It gets quieter without a step, and is silent when the timeline stands.
#[test]
fn songs_fade_out() {
    let mut stage = Stage::new(1, 0.0, &[1]);
    stage.song(SoundFile::new(RATE, 1, vec![0.5; 48000 * 60]), Transport::play(12.0, ShowSeconds(0.0), 0.0));
    stage.go_on(1.0);
    let from = stage.channel(0).len();
    stage.transport(Transport::play(12.0, ShowSeconds(0.0), 0.0).fade_out(ShowSeconds(stage.now)));
    stage.go_on(FADE_OUT + 0.2);
    let heard = &stage.channel(0)[from..];
    assert!((heard[0] - 0.5).abs() < 0.02 && *heard.last().unwrap() == 0.0);
    assert!(heard.windows(2).all(|pair| pair[1] - pair[0] < 1e-3 && pair[0] - pair[1] < 1e-3), "no step");
    let half = heard[(FADE_OUT / 2.0 * RATE) as usize];
    assert!((half - 0.125).abs() < 0.02, "half way: {half}");
}

/// Two songs of the player, constant and equally loud; the second comes in over the first at 1 s.
fn crossing(stage: &Stage) -> PlayingMusic {
    let loudness = Some(SongLoudness { integrated: -8.0, peak: -6.0 });
    let files = ["a.wav", "b.wav"];
    stage.show.songs.set_files([(SongOwner::Music, files.iter().filter_map(|file| SongPlace::beside(PathBuf::from("/none").join(file))).collect())]);
    for file in files {
        let key = (SongOwner::Music, file.to_string());
        let was = stage.show.songs.files()[&key].clone();
        let facts = SongFacts { seconds: 60.0, channels: 1, tempo: SongTempo::None, loudness, peaks: Default::default() };
        stage.show.songs.change(&key, &was, |song| (song.state, song.sound) = (SongFileState::Ready(facts), Some(Arc::new(SoundFile::new(RATE, 1, vec![0.5; 48000 * 60])))));
    }
    stage.show.state.keep_music(&stage.show.state.shared().music().clone().with_files(files.map(String::from)).with_volume(1.0).with_match_loudness(false));
    let run = |song: u32, origin: ShowSeconds| MusicRun { song: MusicSongId(song), file: files[song as usize - 1].into(), origin, from: 0.0, seconds: 60.0, fades_in: false, leaves: None };
    let first = MusicRun { leaves: Some(Leaves::Crossfade(ShowSeconds(1.0 + CROSSFADE))), ..run(1, ShowSeconds(0.0)) };
    PlayingMusic { runs: vec![first, MusicRun { fades_in: true, ..run(2, ShowSeconds(1.0)) }], soon: vec![] }
}

#[test]
fn music_crosses_over() {
    let mut stage = Stage::new(2, 0.0, &[1, 2]);
    stage.show.music.set(Arc::new(crossing(&stage)));
    stage.go_on(4.0);
    let heard = stage.channel(1);
    let at = |seconds: f64| heard[(seconds * RATE) as usize];
    assert!((at(0.9) - 0.5).abs() < 0.01 && (at(3.5) - 0.5).abs() < 0.01, "{} {}", at(0.9), at(3.5));
    assert!((at(2.0) - 0.5 * std::f32::consts::SQRT_2).abs() < 0.02, "both: {}", at(2.0));
    assert!(heard[4800..].windows(2).all(|pair| (pair[1] - pair[0]).abs() < 1e-3), "no step");
    // quieter by its loudness and the volume
    stage.show.state.keep_music(&stage.show.state.shared().music().clone().with_match_loudness(true).with_volume(0.5));
    stage.go_on(0.5);
    let expected = 0.5 * 10f32.powf(-6.0 / 20.0) * 0.25;
    assert!((stage.channel(0).last().unwrap() - expected).abs() < 0.002, "-8 LUFS: 6 dB down");
}

/// Louder only as far as no sample clips; one that clips already is left as it is.
#[test]
fn quiet_songs_do_not_clip() {
    let gain = |integrated, peak| SongLoudness { integrated, peak }.match_gain();
    assert_eq!([gain(-20.0, -10.0), gain(-20.0, -2.0), gain(-20.0, 0.5), gain(-6.0, 0.0)], [6.0, 2.0, 0.0, -8.0]);
}

/// Left and right on every pair; both on an output that is alone; never the click.
#[test]
fn music_on_the_chosen_outputs() {
    let mut stage = Stage::new(4, 0.0, &[1, 2, 3, 4]);
    stage.show.music.set(Arc::new(crossing(&stage)));
    stage.go_on(0.1);
    let outputs = stage.show.state.shared().sound();
    let on = |channels: usize, ids: &[u32]| {
        let to: Vec<_> = ids.iter().filter_map(|id| outputs.find(SoundOutputId(*id))).collect();
        paired_gains(channels, &to, &stage.player.open[0]).chunks(4).map(<[f32]>::to_vec).collect::<Vec<_>>()
    };
    assert_eq!(on(2, &[1, 2, 3, 4]), [[1.0, 0.0, 1.0, 0.0], [0.0, 1.0, 0.0, 1.0]]);
    assert_eq!(on(3, &[1, 2]), [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0; 4]]);
    assert_eq!(on(2, &[3]), [[0.0, 0.0, 0.5, 0.0], [0.0, 0.0, 0.5, 0.0]]);
    assert_eq!(on(1, &[1, 2]), [[1.0, 1.0, 0.0, 0.0]]);
}

#[test]
fn no_song_no_device() {
    let mut stage = Stage::new(3, 0.0, &[1]);
    stage.go_on(0.1);
    assert_eq!(stage.state.lock().opened, 0);
}

/// Heard on its output alone, without any song; the device is let go afterwards.
#[test]
fn a_test_sound() {
    let mut stage = Stage::new(3, 0.0, &[1, 3]);
    stage.go_on(0.2);
    stage.show.sound.test(SoundOutputId(2));
    stage.go_on(1.0);
    let loudest = |stage: &Stage, channel: usize| stage.channel(channel).iter().fold(0.0f32, |loudest, sample| loudest.max(sample.abs()));
    assert_eq!((loudest(&stage, 0), loudest(&stage, 1)), (0.0, 0.0));
    assert!(loudest(&stage, 2) > 0.2);
    assert!(stage.show.sound.view().open.is_some());
    stage.go_on(2.0);
    assert_eq!((stage.show.sound.view().open, stage.state.lock().opened), (None, 1));
}

#[test]
fn one_device_for_all() {
    let mut stage = Stage::new(3, 0.0, &[1, 2]);
    let mut sound = stage.show.state.read(|state| state.sound());
    sound.outputs[1].device = "USB".into();
    stage.show.state.command(SettingsCommand::SetSoundOutputs { outputs: sound }).unwrap();
    stage.song(clicks(5, 2), Transport::play(10.0, ShowSeconds(0.0), 0.0));
    stage.go_on(0.5);
    assert!(stage.show.sound.view().warnings[0].starts_with("\"out 2\" is silent: all sound goes to one device"));
}

/// Left a tone of 440 Hz, right one of 660 Hz, for a minute.
fn two_tones() -> SoundFile {
    let tone = |hz: f64, i: usize| (std::f64::consts::TAU * hz * i as f64 / RATE).sin() as f32 * 0.5;
    SoundFile::new(RATE, 2, (0..48000 * 60).flat_map(|i| [tone(440.0, i), tone(660.0, i)]).collect())
}

/// The timeline stands; its playhead moved by hand is heard on the monitors (left and right), never on the PA.
#[test]
fn the_scrub_on_the_monitors_only() {
    let mut stage = Stage::new(4, 0.0, &[1, 2, 3, 4]);
    stage.monitors(&[3, 4], "Fireface");
    stage.song(two_tones(), Transport::Stopped(20.0));
    stage.show.sound.edited(Some(SceneId::from(SCENE)));
    stage.go_on(0.2);
    let from = stage.frames();
    stage.scrub(20.0, 1.0, 0.5);
    assert_eq!((stage.loudest(0, 0, false), stage.loudest(1, 0, false)), (0.0, 0.0), "nothing on the PA");
    assert!(stage.loudest(2, from, false) > 0.3 && stage.loudest(3, from, false) > 0.3, "the monitors hear it");
    let monitor_left = stage.channel(2);
    let heard = &monitor_left[from + 9600..from + 9600 + 4800];
    let crossings = heard.windows(2).filter(|pair| (pair[0] < 0.0) != (pair[1] < 0.0)).count() as f64 / 2.0 / 0.1;
    assert!((crossings - 440.0).abs() < 30.0, "left is left, at its pitch: {crossings} Hz");
    // standing, it goes quiet
    stage.go_on(0.3);
    let end = stage.channel(2);
    assert!(end[end.len() - 4800..].iter().all(|sample| sample.abs() < 1e-3));
}

/// While the timeline plays: the PA has it as before, the monitors have it when it is open in an editor; the music player and the
/// test sound never are on a monitor.
#[test]
fn the_show_never_on_the_monitors() {
    let mut stage = Stage::new(4, 0.0, &[1, 2, 3, 4]);
    stage.monitors(&[3, 4], "Fireface");
    stage.song(two_tones(), Transport::play(11.0, ShowSeconds(0.0), 0.0));
    stage.go_on(0.5);
    assert!(stage.loudest(0, 0, false) > 0.3 && stage.loudest(1, 0, false) > 0.3);
    assert_eq!(stage.loudest(2, 0, false) + stage.loudest(3, 0, false), 0.0, "not open in an editor: not on the monitors");
    stage.show.sound.edited(Some(SceneId::from(SCENE)));
    let from = stage.frames();
    stage.go_on(0.5);
    assert!(stage.loudest(2, from + 4800, false) > 0.3 && stage.loudest(3, from + 4800, false) > 0.3, "open in an editor: on the monitors too");
    stage.transport(Transport::Stopped(12.0));
    stage.show.music.set(Arc::new(crossing(&stage)));
    stage.show.sound.test(SoundOutputId(3));
    let from = stage.frames();
    stage.go_on(1.0);
    assert!(stage.loudest(0, from, false) > 0.3, "the music on the PA");
    assert_eq!(stage.loudest(2, from + 4800, false) + stage.loudest(3, from + 4800, false), 0.0, "neither music nor a test sound on a monitor");
}

/// Without a monitor output the scrub is silent, and nothing else changes.
#[test]
fn no_monitor_no_scrub() {
    let mut stage = Stage::new(2, 0.0, &[1, 2]);
    stage.song(two_tones(), Transport::Stopped(20.0));
    stage.show.sound.edited(Some(SceneId::from(SCENE)));
    stage.scrub(20.0, 1.0, 0.5);
    assert!(stage.state.lock().written.iter().all(|sample| *sample == 0.0));
    assert!(stage.show.sound.view().warnings.is_empty());
}

/// Monitors on headphones of their own: two devices, each with its sound.
#[test]
fn the_monitor_on_a_device_of_its_own() {
    let mut stage = Stage::new(2, 0.0, &[1, 2, 1, 2]);
    stage.monitors(&[3, 4], "Phones");
    stage.song(two_tones(), Transport::Stopped(20.0));
    stage.show.sound.edited(Some(SceneId::from(SCENE)));
    stage.scrub(20.0, -0.5, 0.5);
    assert!(stage.loudest(0, 0, true) > 0.2 && stage.loudest(1, 0, true) > 0.2, "on Phones");
    assert_eq!(stage.loudest(0, 0, false) + stage.loudest(1, 0, false), 0.0, "not on the PA");
    assert_eq!((stage.state.lock().opened, stage.phones.lock().opened), (1, 1));
    assert_eq!(stage.show.sound.view().open.as_deref(), Some("Fireface · Phones"));
    assert!(stage.show.sound.view().warnings.is_empty(), "{:?}", stage.show.sound.view().warnings);
}

/// The delay test's clicks: on every output of the show, each heard `delay` after the frame it is for, as a song's sample is; a
/// bigger delay hears it later by as much.
#[test]
fn delay_test_clicks_heard_delay_after_their_frame() {
    for delay in [0.0, 0.08, -0.02] {
        let mut stage = Stage::new(3, 0.0, &[1, 2, 3]);
        stage.monitors(&[3], "Fireface");
        let mut sound = stage.show.state.read(|state| state.sound());
        sound.delay = delay * 1000.0;
        stage.show.state.command(SettingsCommand::SetSoundOutputs { outputs: sound }).unwrap();
        stage.go_on(0.2);
        stage.show.sound.clicks(&[ShowSeconds(1.0), ShowSeconds(2.0)]);
        stage.go_on(1.0);
        assert!(stage.show.sound.view().open.is_some(), "opened for them");
        stage.go_on(2.0);
        let heard = clicked(&stage.channel(0), 0.3);
        assert_eq!(heard.len(), 2, "delay {delay}: {heard:?}");
        assert_eq!(clicked(&stage.channel(1), 0.3), heard, "on every output of the show");
        assert_eq!(stage.loudest(2, 0, false), 0.0, "never on a monitor");
        for (frame, at) in heard.iter().zip([1.0, 2.0]) {
            let late = stage.moment(*frame) - at;
            assert!((late - delay).abs() < 0.002, "delay {delay}: heard {:.1} ms after its frame", late * 1000.0);
        }
        assert_eq!(stage.show.sound.view().open, None, "let go once they are heard");
    }
}
