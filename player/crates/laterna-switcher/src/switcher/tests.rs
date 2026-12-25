//! The switcher's tests: a switcher of one ME over the test show, operated by commands, seen in snapshots.

use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_base_gl::{self as gl, OffscreenGlContext};
use laterna_show_timeline::TimelineCommand;
use laterna_core::show::settings::FadesWithFtb;
use laterna_core::api::command::{Command, NewRouting, NewTimeline, OutputCommand, RouteAnswer, RouteRequest, WizardRequest, ShowCommand, SceneCommand};
use laterna_show_mixing::{Automix, Brightness, DskCommand, MeCommand, Take, TransitionRate};
use laterna_show_music::{MusicCommand, MusicTransport};
use laterna_core::show::routing::me_edit::{DskCount, MeEdit, PictureSide};
use laterna_show_types::ids::{BankId, DskId, MeId, MeName, PresetSlot, SceneId};
use laterna_core::api::answer::{Answered, RequestId};
use laterna_core::api::handle::SwitcherHandle;
use laterna_core::api::snapshot::Snapshot;
use laterna_core::api::song_view::{SongFacts, SongFileState, SongOwner, SongTempo};
use laterna_core::ports::{ConfigStore, NoWindows, Windows as WindowsPort};
use laterna_core::show::config::{MeConfig, MeSpec, NewGroup, ShowConfig};
use laterna_show_types::palette::KeepsColors;
use laterna_core::show::routing::output_window::WindowId;
use laterna_core::show::routing::route::{Feed, Route, Shown, Sink};
use laterna_core::show::settings::{AutoRestart, EditorReload, ShowMode, Startup, WindowMode};
use laterna_show_timeline::testing::MemoryTimelines;
use laterna_core::testing::MemoryConfig;
use laterna_source::ParamValue;
use serde_json::json;

use crate::clock::FrameRate;
use crate::testing::TestShow;
use crate::testing::{grouped_show, pair_show, pixel_if_drawn, recorded, recording_outputs, test_show, timeline_show, TestLoader};
use super::{Config, Ports, Switcher};

pub(super) fn me(name: &str) -> MeSpec {
    MeSpec { name: name.into(), config: MeConfig { width: PictureSide::new(32), height: PictureSide::new(18), dsks: DskCount::new(2), ..Default::default() }, routes: vec![] }
}

/// An ME as Setup saves it.
fn edit(was: Option<&str>, name: &str, width: i32, height: i32, dsks: Option<usize>) -> MeEdit {
    MeEdit { was: was.map(MeName::from), name: name.into(), width: PictureSide::new(width), height: PictureSide::new(height), dsks: dsks.and_then(DskCount::new), frame_rate: None }
}

/// A switcher of one ME "A" over the test show, its config kept in memory.
fn start(gl: &OffscreenGlContext) -> (Switcher, Arc<MemoryConfig>) {
    start_show(gl, test_show(), vec![me("A")])
}

fn start_show(gl: &OffscreenGlContext, show: TestShow, mes: Vec<MeSpec>) -> (Switcher, Arc<MemoryConfig>) {
    start_with_windows(gl, show, mes, Arc::new(NoWindows))
}

/// Headless, the multiview in window 1.
fn config(mes: Vec<MeSpec>, startup: Startup) -> Config {
    Config { mes, reference: None, frame_rate: FrameRate::per_second(30), vsync: false, transition_rate: TransitionRate::from_secs(0.2), automix: None, startup, editor_reload: EditorReload::PreviewOnly, multiview: vec![Route::floating_multiview(WindowId(1))], surfaces: vec![], auto_restart_all: AutoRestart(false), window_mode: WindowMode::Headless, measure: None }
}

/// Recording outputs, timelines in memory.
fn ports(gl: &OffscreenGlContext, show: &TestShow, config: Option<Arc<MemoryConfig>>, windows: Arc<dyn WindowsPort>) -> Ports {
    Ports { store: show.store.clone(), sources: Arc::new(TestLoader), outputs: Arc::new(recording_outputs), config: config.map(|config| config as Arc<dyn ConfigStore>), timelines: Arc::new(MemoryTimelines::default()), windows, wizard: None, log: |_| vec![], gl: gl.share_group() }
}

/// ... whose multiview is in window 1.
pub(super) fn start_with_windows(gl: &OffscreenGlContext, show: TestShow, mes: Vec<MeSpec>, windows: Arc<dyn WindowsPort>) -> (Switcher, Arc<MemoryConfig>) {
    let saved = Arc::new(MemoryConfig::new(ShowConfig { mes: mes.clone(), groups: show.catalog.groups().to_vec(), frame_rate: None, reference: None, multiview: vec![Route::floating_multiview(WindowId(1))], surfaces: vec![], keep_display_mode: false }));
    let switcher = Switcher::start(config(mes, Startup::Fresh), show.catalog.clone(), ports(gl, &show, Some(saved.clone()), windows)).unwrap();
    switcher.handle().send(Command::Show(ShowCommand::SetMode { mode: ShowMode::Setup }));
    (switcher, saved)
}

/// In show mode the installation stays as it is: a routing and other MEs are refused, with the reason; the scenes play on.
#[test]
fn show_mode_keeps_the_installation() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let (sw, saved) = start(&gl);
    let h = sw.handle();
    let before = saved.saved();
    h.send(Command::Show(ShowCommand::SetMode { mode: ShowMode::Show }));
    let (route, group) = (RequestId::fresh(), RequestId::fresh());
    let request = RouteRequest::ApplyWithRestart(NewRouting { mes: Some(vec![edit(Some("A"), "B", 32, 18, None)]), ..Default::default() });
    h.send(Command::Outputs(OutputCommand::Route { id: route, request }));
    h.send(Command::Show(ShowCommand::AddGroup { id: group, group: NewGroup { name: "x".into(), folder: "x".into() } }));
    let RouteAnswer::Refused { error: refused } = answer(&h, route, |s| s.answers.route.as_ref()) else { panic!("not refused") };
    assert!(refused.contains("setup mode"), "{}", refused);
    assert_eq!(answer(&h, group, |s| s.answers.group.as_ref()), Err(refused));
    assert_eq!(saved.saved(), before);
    h.send(Command::Me(MeId(0), MeCommand::Cue { scene: id("01-red") }));
    until(&h, "a cue", |s| rows(s).1 == Some(SceneId(id("01-red").0)));
}

/// Waits (20 s at most) until the snapshot shows `ok`.
pub(super) fn until(h: &SwitcherHandle, what: &str, ok: impl Fn(&Snapshot) -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !ok(&h.snapshot()) {
        assert!(Instant::now() < end, "{}: {:?}", what, h.snapshot().mes[0].view);
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Waits (20 s at most) until the snapshot answers request `id`, and returns the answer.
pub(super) fn answer<T: Clone>(h: &SwitcherHandle, id: RequestId, kind: impl Fn(&Snapshot) -> Option<&Answered<T>>) -> T {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(a) = kind(&h.snapshot()).filter(|a| a.id == id) {
            return a.answer.clone();
        }
        assert!(Instant::now() < end, "no answer to {:?}", id);
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn rows(s: &Snapshot) -> (Option<SceneId>, Option<SceneId>) {
    let v = &s.mes[0].view;
    (v.program.as_ref().map(|p| p.scene.clone()), v.preview.as_ref().map(|p| p.scene.clone()))
}

pub(super) fn id(s: &str) -> SceneId {
    SceneId(format!("video/{}", s))
}

/// Cue, CUT and AUTO as on an ATEM: after a take the old program sits on preview.
#[test]
fn cue_cut_auto() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let (sw, _) = start(&gl);
    let h = sw.handle();
    let some = |s: &str| Some(id(s));
    h.send(Command::Me(MeId(0), MeCommand::Cue { scene: id("01-red") }));
    until(&h, "cued", |s| rows(s).1 == some("01-red"));
    h.send(Command::Me(MeId(0), MeCommand::Cut));
    until(&h, "cut", |s| rows(s).0 == some("01-red"));
    h.send(Command::Me(MeId(0), MeCommand::Cue { scene: id("02-glow") }));
    until(&h, "cued", |s| rows(s).1 == some("02-glow") && s.mes[0].view.loading.is_empty());
    h.send(Command::Me(MeId(0), MeCommand::Auto));
    until(&h, "auto", |s| rows(s) == (some("02-glow"), some("01-red")));
}

/// An ME that runs itself: it cues and cuts from black on, one background after the other, no key; off, it stays as it is.
#[test]
fn automix_runs_an_me() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let (sw, _) = start(&gl);
    let h = sw.handle();
    let settings = Automix { gap: "2".parse().unwrap(), take: Take::Cut };
    h.send(Command::Me(MeId(0), MeCommand::Automix { automix: Some(settings) }));
    until(&h, "on", |s| s.mes[0].automix == Some(settings));
    let mut played = vec![];
    for _ in 0..3 {
        until(&h, "a take", |s| rows(s).0.is_some() && rows(s).0 != played.last().cloned());
        played.extend(rows(&h.snapshot()).0);
    }
    assert!(!played.contains(&id("03-lt-key")), "{:?}", played);
    h.send(Command::Me(MeId(0), MeCommand::Automix { automix: None }));
    until(&h, "off", |s| s.mes[0].automix.is_none());
}

/// A key armed from the grid and taken with the next CUT; the active ME and its bank are the switcher's.
#[test]
fn keys_and_the_active_me() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let (sw, _) = start(&gl);
    let h = sw.handle();
    h.send(Command::Me(MeId(0), MeCommand::Dsk { dsk: DskId(1), command: DskCommand::Arm { scene: id("03-lt-key"), armed: true } }));
    until(&h, "armed", |s| s.mes[0].view.dsks.get(1).is_some_and(|k| k.tie && k.source.as_ref().map(|s| s.as_str()) == Some("video/03-lt-key")));
    h.send(Command::Me(MeId(0), MeCommand::Cut));
    until(&h, "on air", |s| s.mes[0].view.dsks[1].on_air);
    h.send(Command::Show(ShowCommand::Bank { me: MeId(0), bank: BankId(2) }));
    h.send(Command::Show(ShowCommand::ActiveMe { me: MeId(5) }));
    until(&h, "bank", |s| s.mes[0].bank == BankId(2) && s.active_me == MeId(0));
}

/// Values are kept per scene; a preset brings them back.
#[test]
fn values_and_presets() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let (sw, _) = start(&gl);
    let h = sw.handle();
    let glow = id("02-glow");
    let level = |s: &Snapshot| s.state.controls(&glow).values().get("level").cloned();
    let set = |v: f64| h.send(Command::Scene(glow.clone(), SceneCommand::SetValue { name: "level".into(), value: ParamValue::Float(v) }));
    set(0.5);
    until(&h, "set", |s| level(s) == Some(ParamValue::Float(0.5)));
    h.send(Command::Scene(glow.clone(), SceneCommand::StorePreset { slot: PresetSlot(1) }));
    set(0.9);
    until(&h, "set again", |s| level(s) == Some(ParamValue::Float(0.9)));
    h.send(Command::Scene(glow.clone(), SceneCommand::RecallPreset { slot: PresetSlot(1) }));
    until(&h, "recalled", |s| level(s) == Some(ParamValue::Float(0.5)));
}

/// A timeline is edited and played by commands; cut to program it plays on, locked: edits are refused until it is
/// unlocked, or off air again.
#[test]
fn a_timeline_on_air_is_locked() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let (sw, _) = start_show(&gl, timeline_show(), vec![me("A")]);
    let h = sw.handle();
    let send = |command| h.send(Command::Timeline(id("02-timeline"), command));
    let clip = |n: u32| {
        let edits = json!([{"do": "putClip", "target": {"me": "A"}, "clip": {"id": n, "start": n * 10, "length": 5, "scene": "video/01-red"}}]);
        send(TimelineCommand::Edit { edits: serde_json::from_value(edits).unwrap() })
    };
    let clips = |s: &Snapshot| s.timelines[0].timeline.tracks.first().map_or(0, |track| track.clips.len());
    clip(1);
    until(&h, "edited", |s| s.timelines.len() == 1 && clips(s) == 1);
    send(TimelineCommand::Seek { at: 60.0 });
    send(TimelineCommand::Play);
    until(&h, "plays", |s| s.timelines[0].playing && s.timelines[0].position > 60.1);
    assert!(!h.snapshot().timelines[0].locked, "off air");
    let to_program = |scene| {
        h.send(Command::Me(MeId(0), MeCommand::Program { scene: id(scene) }));
        until(&h, "on program", |s| rows(s).0 == Some(id(scene)));
    };
    to_program("02-timeline");
    until(&h, "locked", |s| s.timelines[0].on_air && s.timelines[0].locked);
    clip(2);
    send(TimelineCommand::Lock { locked: false });
    clip(3);
    until(&h, "unlocked", |s| !s.timelines[0].locked && s.timelines[0].revision == 2);
    assert_eq!(clips(&h.snapshot()), 2, "the one while it was locked is not there");
    to_program("01-red");
    until(&h, "off air", |s| !s.timelines[0].on_air);
    assert!(h.snapshot().timelines[0].playing, "a cut does not stop it");
}

/// The music player and a timeline with songs: whoever starts fades the other out, but not a timeline on air.
#[test]
fn one_music_at_a_time() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let (sw, _) = start_show(&gl, timeline_show(), vec![me("A")]);
    let songs = sw.sound_reads().playing.songs;
    let h = sw.handle();
    let timeline = |command| h.send(Command::Timeline(id("02-timeline"), command));
    let music = |command| h.send(Command::Music(command));
    let fades = |s: &Snapshot| matches!(s.music.transport, MusicTransport::FadingOut { .. });
    let plays = |s: &Snapshot| matches!(s.music.transport, MusicTransport::Playing { .. });
    let song = json!([{"do": "putSong", "song": {"id": 1, "file": "a.wav", "start": 0.0, "length": 600.0, "grid": {"bpm": 120.0, "first": 0.0}}}]);
    timeline(TimelineCommand::Edit { edits: serde_json::from_value(song).unwrap() });
    music(MusicCommand::AddSongs { files: vec!["a.mp3".into()] });
    let key = (SongOwner::Music, "a.mp3".to_string());
    until(&h, "looked for", |_| songs.files().contains_key(&key));
    let facts = SongFacts { seconds: 600.0, channels: 1, tempo: SongTempo::None, loudness: None, peaks: Default::default() };
    let sound = Arc::new(laterna_base_media::audio::SoundFile::new(10.0, 1, vec![0.0; 6000]));
    let was = songs.files()[&key].clone();
    songs.change(&key, &was, |file| (file.state, file.sound) = (SongFileState::Ready(facts), Some(sound)));

    music(MusicCommand::PlayMusic);
    until(&h, "music", plays);
    timeline(TimelineCommand::Play);
    until(&h, "the timeline ends the music", |s| fades(s) && s.timelines[0].playing);
    music(MusicCommand::PlayMusic);
    until(&h, "the music ends the timeline", |s| plays(s) && s.timelines[0].fading_out);
    // on air
    h.send(Command::Me(MeId(0), MeCommand::Program { scene: id("02-timeline") }));
    until(&h, "on air", |s| s.timelines[0].on_air);
    assert!(plays(&h.snapshot()), "a timeline that comes on air is not heard before its Play");
    timeline(TimelineCommand::Play);
    until(&h, "on air it plays", |s| s.music.held_by == Some(id("02-timeline")) && fades(s));
    music(MusicCommand::PlayMusic);
    music(MusicCommand::SetMusicVolume { volume: 0.25 });
    until(&h, "both carried out", |s| s.state.music().volume() == 0.25);
    assert!(!plays(&h.snapshot()) && !h.snapshot().timelines[0].fading_out, "it does not start");
}

/// The show ends while a timeline plays: started again, it stands where it was and waits for Play. A fresh start begins
/// at its start.
#[test]
fn a_timeline_stands_where_it_was_left() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let show = timeline_show();
    let start = |startup| {
        Switcher::start(config(vec![me("A")], startup), show.catalog.clone(), ports(&gl, &show, None, Arc::new(NoWindows))).unwrap()
    };
    let first = start(Startup::Fresh);
    let h = first.handle();
    let send = |command| h.send(Command::Timeline(id("02-timeline"), command));
    send(TimelineCommand::Seek { at: 60.0 });
    send(TimelineCommand::Play);
    until(&h, "plays", |s| s.timelines[0].position > 60.1);
    drop(first);
    let left = show.store.saved().timeline_positions()[&id("02-timeline")];
    assert!(left > 60.1, "{}", left);
    let again = start(Startup::LastOnAir);
    let timeline = again.handle().snapshot().timelines[0].clone();
    assert_eq!((timeline.playing, timeline.position), (false, left));
    drop(again);
    assert_eq!(start(Startup::Fresh).handle().snapshot().timelines[0].position, 0.0);
}

/// A timeline of two MEs is cued and taken on both; leaving it, each goes to its own preview.
#[test]
fn a_timeline_links_its_mes() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let (sw, _) = start_show(&gl, timeline_show(), vec![me("A"), me("B"), me("C")]);
    let h = sw.handle();
    let clip = |n: u32, me: &str| json!({"do": "putClip", "target": {"me": me}, "clip": {"id": n, "start": 0, "length": 5, "scene": "video/01-red"}});
    h.send(Command::Timeline(id("02-timeline"), TimelineCommand::Edit { edits: serde_json::from_value(json!([clip(1, "A"), clip(2, "B")])).unwrap() }));
    let send = |me: usize, command| h.send(Command::Me(MeId(me), command));
    let shows = |s: &Snapshot, me: usize, program: &str, preview: &str| {
        let view = &s.mes[me].view;
        let is = |scene: Option<&SceneId>, name: &str| scene.is_some_and(|scene| scene.as_str() == format!("video/{}", name));
        view.transition_position.is_none() && is(view.program.as_ref().map(|p| &p.scene), program) && is(view.preview.as_ref().map(|p| &p.scene), preview)
    };
    for me in 0..3 {
        send(me, MeCommand::Program { scene: id("01-red") });
        send(me, MeCommand::Cue { scene: id("03-glow") });
    }
    until(&h, "by hand", |s| (0..3).all(|me| shows(s, me, "01-red", "03-glow")));
    send(1, MeCommand::Cue { scene: id("02-timeline") });
    until(&h, "cued on both", |s| shows(s, 0, "01-red", "02-timeline") && shows(s, 1, "01-red", "02-timeline"));
    send(0, MeCommand::Auto);
    until(&h, "on air on both", |s| shows(s, 0, "02-timeline", "01-red") && shows(s, 1, "02-timeline", "01-red"));
    send(0, MeCommand::Cue { scene: id("03-glow") });
    until(&h, "the next cued on one", |s| shows(s, 0, "02-timeline", "03-glow"));
    send(1, MeCommand::Cut);
    until(&h, "each to its own", |s| shows(s, 0, "03-glow", "02-timeline") && shows(s, 1, "01-red", "02-timeline"));
    assert!(shows(&h.snapshot(), 2, "01-red", "03-glow"), "C has no track: as it was");
}

/// While a timeline is on program, the DSK it has a track for is its; the operator's key is there again afterwards.
#[test]
fn a_timeline_takes_its_dsk() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    gl.release_current();
    // (GL in turns, as the program does it on ANGLE over OpenGL: draws of several threads at once get lost there)
    gl::SERIALIZE.store(true, std::sync::atomic::Ordering::Relaxed);
    let route = Route { shows: Shown::Me { me: "A".into(), feed: Feed::Dsk(DskId(0)), ftb: FadesWithFtb(true) }, ..Route::program(Sink::Syphon("timeline-dsk".into()), &"A".into()) };
    let (sw, _) = start_show(&gl, timeline_show(), vec![MeSpec { routes: vec![route], ..me("A") }]);
    let h = sw.handle();
    // red and alpha of the DSK's feed
    let until_key = |what: &str, wanted: [u8; 2]| {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let seen = recorded("timeline-dsk").last().map(|(_, rgba)| [rgba[0], rgba[3]]);
            if seen == Some(wanted) {
                return;
            }
            assert!(Instant::now() < end, "{}: {:?}, not {:?}", what, seen, wanted);
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    let edits = json!([{"do": "putClip", "target": {"me": "A", "dsk": 0}, "clip": {"id": 1, "start": 0, "length": 5, "scene": "video/01-red"}}]);
    h.send(Command::Timeline(id("02-timeline"), TimelineCommand::Edit { edits: serde_json::from_value(edits).unwrap() }));
    let dsk = |command| h.send(Command::Me(MeId(0), MeCommand::Dsk { dsk: DskId(0), command }));
    dsk(DskCommand::Source { scene: id("03-glow") });
    until(&h, "the operator's key", |s| s.mes[0].view.dsks.first().is_some_and(|key| key.source.is_some()));
    dsk(DskCommand::Cut { on_air: true });
    until_key("the operator's key, black", [0, 255]);
    let program = |scene| h.send(Command::Me(MeId(0), MeCommand::Program { scene: id(scene) }));
    program("02-timeline");
    until_key("the timeline's, red", [255, 255]);
    program("01-red");
    until_key("the operator's again", [0, 255]);
    dsk(DskCommand::Cut { on_air: false });
    until_key("none", [0, 0]);
    drop(sw);
    gl::SERIALIZE.store(false, std::sync::atomic::Ordering::Relaxed);
}

/// A folder of scenes comes into the show while it plays; what cannot be added changes nothing.
#[test]
fn a_folder_comes_on_air() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let show = grouped_show();
    show.catalog.set_groups(show.catalog.groups()[..1].to_vec()).unwrap();
    let (sw, _) = start_show(&gl, show, vec![me("A")]);
    let h = sw.handle();
    let scenes = || h.snapshot().scenes.len();
    let before = scenes();
    let ask = RequestId::fresh();
    h.send(Command::Show(ShowCommand::AddGroup { id: ask, group: NewGroup { name: "songs".into(), folder: "/test/songs".into() } }));
    assert_eq!(answer(&h, ask, |s| s.answers.group.as_ref()), Ok(()));
    assert!(scenes() > before, "{} {}", scenes(), before);
    assert_eq!(sw.ending(), None);
}

/// A new timeline is there once it is answered; one that cannot be made says why.
#[test]
fn a_new_timeline_is_answered() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let (sw, _) = start(&gl);
    let h = sw.handle();
    let ask = |group: &str, name: &str| {
        let ask = RequestId::fresh();
        h.send(Command::Show(ShowCommand::NewTimeline { id: ask, timeline: NewTimeline { group: group.into(), name: name.into() } }));
        answer(&h, ask, |s| s.answers.timeline.as_ref())
    };
    assert_eq!(ask("none", "evening"), Err("no group none".into()));
    assert_eq!(ask("video", "evening"), Ok(()));
    assert_eq!(ask("video", "evening"), Err("it is there already".into()));
}

/// The same number of MEs with other settings: the ME is started again in place (a new name, size and keys), what
/// was on it comes back, its routes and brightness follow it; no restart.
#[test]
fn changed_mes_are_rebuilt_in_place() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let (sw, saved) = start(&gl);
    let h = sw.handle();
    let route = serde_json::from_value::<Route>(json!({"syphon": "rebuilt-a", "me": "A"})).unwrap();
    let ask = |request: RouteRequest| {
        let ask = RequestId::fresh();
        h.send(Command::Outputs(OutputCommand::Route { id: ask, request }));
        matches!(answer(&h, ask, |s| s.answers.route.as_ref()), RouteAnswer::Applied { saved: true, .. })
    };
    assert!(ask(RouteRequest::Apply(NewRouting { routes: vec![route.clone()], ..Default::default() })));
    h.send(Command::Me(MeId(0), MeCommand::Brightness { brightness: Brightness::new(0.5) }));
    h.send(Command::Me(MeId(0), MeCommand::Cue { scene: id("01-red") }));
    until(&h, "cued", |s| rows(s).1 == Some("video/01-red".into()));
    let frames = sw.mes()[0].frames.clone();
    let of_wall = |mes| RouteRequest::ApplyWithRestart(NewRouting { routes: vec![route.clone().with_me(&"WALL".into())], mes: Some(vec![mes]), ..Default::default() });
    assert!(ask(of_wall(edit(Some("A"), "WALL", 48, 16, Some(1)))));
    assert_eq!(sw.ending(), None, "no restart");
    let me = &sw.mes()[0];
    assert_eq!((me.name.as_str(), me.frames.width, me.frames.height), ("WALL", 48, 16));
    assert!(!Arc::ptr_eq(&frames, &me.frames), "new frames");
    until(&h, "rebuilt", |s| s.mes[0].name == "WALL" && s.mes[0].size == (48, 16) && s.mes[0].view.dsks.len() == 1 && rows(s).1 == Some("video/01-red".into()));
    let s = h.snapshot();
    assert!(s.outputs.routes[0].shows_me(&"WALL".into()), "the route follows the name");
    assert_eq!((s.state.on_air(&"WALL".into()).brightness.get(), s.state.on_air(&"A".into()).brightness.get()), (0.5, 1.0));
    assert_eq!(saved.read().unwrap().mes[0].name, "WALL");
    // it runs: cut what came back on preview
    h.send(Command::Me(MeId(0), MeCommand::Cut));
    until(&h, "cut", |s| rows(s).0 == Some("video/01-red".into()));
    // the same settings again: nothing is started again
    let frames = sw.mes()[0].frames.clone();
    assert!(ask(of_wall(edit(Some("WALL"), "WALL", 48, 16, Some(1)))));
    assert!(Arc::ptr_eq(&frames, &sw.mes()[0].frames));
}

/// Answers come out in the snapshot: every handle sees the same one, the latest per kind.
#[test]
fn every_handle_sees_the_answer() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let (sw, _) = start(&gl);
    let (h, other) = (sw.handle(), sw.handle());
    let refused = RequestId::fresh();
    h.send(Command::Outputs(OutputCommand::Route { id: refused, request: RouteRequest::Apply(NewRouting { frame_rate: Some(FrameRate::per_second(500)), ..Default::default() }) }));
    let mine = answer(&h, refused, |s| s.answers.route.as_ref());
    assert!(matches!(&mine, RouteAnswer::Refused { error } if error.contains("1 to 240")), "{:?}", mine);
    assert_eq!(answer(&other, refused, |s| s.answers.route.as_ref()), mine);
    let retry = RequestId::fresh();
    other.send(Command::Outputs(OutputCommand::Retry(retry)));
    assert_eq!(answer(&h, retry, |s| s.answers.retry.as_ref()), Ok(()));
    assert_eq!(h.snapshot().answers.route.as_ref().map(|a| a.id), Some(refused), "the routing's answer stays");
    let setup = RequestId::fresh();
    h.send(Command::Outputs(OutputCommand::Setup { id: setup, request: WizardRequest::Start { simulate: true } }));
    assert_eq!(answer(&other, setup, |s| s.answers.setup.as_ref()), Err("built without DeckLink".into()));
}

/// An ME that keeps its colours shows the scene on preview in those of its program, another ME the same scene in its own; a
/// colour changed meanwhile changes the kept ones, not the scene.
#[test]
fn an_me_keeps_its_colours() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let (sw, _) = start_show(&gl, pair_show(), vec![me("A"), me("B"), me("C")]);
    let h = sw.handle();
    let (first, second) = (id("01-pair"), id("02-pair"));
    let color = |c: [f64; 4]| SceneCommand::SetValue { name: "colB".into(), value: ParamValue::Color(c) };
    let keep = |on: bool| h.send(Command::Me(MeId(0), MeCommand::KeepColors { on }));
    h.send(Command::Scene(first.clone(), color([0.0, 0.0, 1.0, 1.0])));
    h.send(Command::Me(MeId(0), MeCommand::Program { scene: first.clone() }));
    h.send(Command::Me(MeId(1), MeCommand::Program { scene: second.clone() }));
    until(&h, "on air", |s| s.mes[..2].iter().all(|me| me.view.program.is_some()));
    h.send(Command::Me(MeId(0), MeCommand::Cue { scene: second.clone() }));
    until(&h, "cued", |s| rows(s).1 == Some(SceneId(second.0.clone())));
    // which colours the running copies of the second scene show (0 or 1: the part is lit; black: no frame yet)
    let shown = || {
        let mut colors: Vec<_> = sw.sources.running(&second).iter().map(|copy| pixel_if_drawn(&gl, copy, 2, (4, 4)).unwrap_or_default()).map(|[r, g, b, _]| [r, g, b].map(|part| (part > 64) as u8)).collect();
        colors.sort();
        colors
    };
    let shows = |what: &str, want: &[[u8; 3]]| {
        let end = Instant::now() + Duration::from_secs(20);
        while shown() != want {
            assert!(Instant::now() < end, "{}: {:?}", what, shown());
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let (red, green, blue) = ([1, 0, 0], [0, 1, 0], [0, 0, 1]);
    shows("one copy on both MEs, in its own colour", &[green]);
    keep(true);
    until(&h, "kept", |s| s.per_frame.palette(&"A".into()).is_some() && s.per_frame.palette(&"B".into()).is_none());
    shows("a copy of its own, in the program's colour", &[blue, green]);
    h.send(Command::Scene(second.clone(), color([0.5, 0.0, 0.0, 1.0])));
    shows("the kept colour changed, on this ME", &[green, red]);
    until(&h, "seen", |s| s.info[1].animation_values.get("colB").and_then(|value| value.as_color()).is_some_and(|c| c[0] > 0.4 && c[1] < 0.1));
    assert!(h.snapshot().state.controls(&second).values().is_empty(), "the scene's own colours stay");
    until(&h, "the first too", |s| s.info[0].animation_values.get("colB") == Some(&ParamValue::Color([0.5, 0.0, 0.0, 1.0])));
    // taken, the first one changed on preview, taken, and back: always the colour set last
    h.send(Command::Me(MeId(0), MeCommand::Cut));
    until(&h, "taken", |s| rows(s) == (Some(SceneId(second.0.clone())), Some(SceneId(first.0.clone()))));
    h.send(Command::Scene(first.clone(), color([0.0, 0.0, 1.0, 1.0])));
    shows("changed on preview: on program too", &[blue, green]);
    h.send(Command::Me(MeId(0), MeCommand::Cut));
    until(&h, "back", |s| rows(s) == (Some(SceneId(first.0.clone())), Some(SceneId(second.0.clone()))));
    h.send(Command::Scene(first.clone(), SceneCommand::Hue { name: "colB".into(), pos: 0.1 }));
    shows("changed on program: on preview too", &[green, red]);
    keep(false);
    shows("each in its own again", &[green, green]);
    // with nothing on air: the colours of the next scene that has some
    h.send(Command::Me(MeId(2), MeCommand::KeepColors { on: true }));
    until(&h, "waits", |s| s.per_frame.keeps_colors(&"C".into()) == KeepsColors::Waiting);
    h.send(Command::Me(MeId(2), MeCommand::Program { scene: first.clone() }));
    until(&h, "has them", |s| s.per_frame.keeps_colors(&"C".into()) == KeepsColors::On);
}
