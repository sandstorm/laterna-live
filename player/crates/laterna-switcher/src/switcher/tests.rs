//! The switcher's tests: a switcher of one ME over the test show, operated by commands, seen in snapshots.

use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_base_gl::{self as gl, OffscreenGlContext};
use laterna_core::api::command::{BankId, Command, DskCommand, DskId, IdentifyRequest, InternalCommand, MeCommand, MeEdit, MeId, OutputCommand, PresetSlot, RouteRequest, SceneId, WizardRequest, ShowCommand, SceneCommand, TimelineCommand, WindowCommand, WindowPlace, WindowRequest};
use laterna_core::api::answer::{Answered, RequestId};
use laterna_core::api::handle::SwitcherHandle;
use laterna_core::api::snapshot::Snapshot;
use laterna_core::ports::{ConfigStore, NoWindows, Windows};
use laterna_core::show::brightness::Brightness;
use laterna_core::show::config::{DisplayId, GroupEdit, MeConfig, MeName, MeSpec, MultiviewWindow, ShowConfig};
use laterna_core::show::palette::KeepsColors;
use laterna_core::show::route::{Feed, OutputName, Route, Sink};
use laterna_core::show::settings::{AlwaysOnTop, EditorReload, ShowMode, Startup, TransitionRate, WindowMode};
use laterna_core::testing::{MemoryConfig, MemoryTimelines};
use laterna_source::ParamValue;
use parking_lot::Mutex;
use serde_json::json;

use crate::clock::FrameRate;
use crate::show::Show;
use crate::testing::{grouped_show, pair_show, read_pixel, recorded, recording_outputs, test_show, timeline_show};
use super::{Config, Ending, Ports, Switcher};

fn me(name: &str) -> MeSpec {
    MeSpec { name: name.into(), config: MeConfig { width: Some(32), height: Some(18), dsks: Some(2), ..Default::default() }, routes: vec![], window: None }
}

/// An ME as Setup saves it.
fn edit(was: Option<&str>, name: &str, width: u32, height: u32, dsks: Option<u32>) -> MeEdit {
    MeEdit { was: was.map(MeName::from), name: name.into(), width: Some(width), height: Some(height), dsks, frame_rate: None }
}

/// A switcher of one ME "A" over the test show, its config kept in memory.
fn start(gl: &OffscreenGlContext) -> (Switcher, Arc<MemoryConfig>) {
    let (show, _) = test_show();
    start_show(gl, show, vec![me("A")])
}

fn start_show(gl: &OffscreenGlContext, show: Show, mes: Vec<MeSpec>) -> (Switcher, Arc<MemoryConfig>) {
    start_with_windows(gl, show, mes, Arc::new(NoWindows))
}

fn start_with_windows(gl: &OffscreenGlContext, show: Show, mes: Vec<MeSpec>, windows: Arc<dyn Windows>) -> (Switcher, Arc<MemoryConfig>) {
    let saved = Arc::new(MemoryConfig::new(ShowConfig { mes: mes.clone(), groups: show.catalog.groups().to_vec(), frame_rate: None, reference: None, multiview: Some(MultiviewWindow::default()), always_on_top: None, keep_display_mode: false }));
    let config = Config { mes, reference: None, frame_rate: FrameRate::per_second(30), vsync: false, transition_rate: TransitionRate::from_secs(0.2), automix: None, startup: Startup::Fresh, editor_reload: EditorReload::PreviewOnly, multiview: Some(MultiviewWindow::default()), always_on_top: AlwaysOnTop(false), window_mode: WindowMode::Headless, measure: None };
    let ports = Ports { outputs: Arc::new(recording_outputs), config: Some(saved.clone()), timelines: Arc::new(MemoryTimelines::default()), windows, wizard: None, log: |_| vec![], gl: gl.share_group() };
    let switcher = Switcher::start(config, show, ports).unwrap();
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
    let (route, mes) = (RequestId::fresh(), RequestId::fresh());
    h.send(Command::Outputs(OutputCommand::Route { id: route, request: RouteRequest { routes: vec![], windows: vec![], frame_rate: None, trim: false } }));
    h.send(Command::Show(ShowCommand::Mes { id: mes, mes: vec![edit(Some("A"), "B", 32, 18, None)] }));
    let refused = answer(&h, route, |s| s.answers.route.as_ref()).error.unwrap();
    assert!(refused.contains("setup mode"), "{}", refused);
    assert_eq!(answer(&h, mes, |s| s.answers.mes.as_ref()), Err(refused));
    assert_eq!(saved.saved(), before);
    h.send(Command::Me(MeId(0), MeCommand::Cue { scene: id("01-red") }));
    until(&h, "a cue", |s| rows(s).1 == Some(id("01-red").0));
}

/// Waits (20 s at most) until the snapshot shows `ok`.
fn until(h: &SwitcherHandle, what: &str, ok: impl Fn(&Snapshot) -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !ok(&h.snapshot()) {
        assert!(Instant::now() < end, "{}: {:?}", what, h.snapshot().mes[0].view);
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Waits (20 s at most) until the snapshot answers request `id`, and returns the answer.
fn answer<T: Clone>(h: &SwitcherHandle, id: RequestId, kind: impl Fn(&Snapshot) -> Option<&Answered<T>>) -> T {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(a) = kind(&h.snapshot()).filter(|a| a.id == id) {
            return a.answer.clone();
        }
        assert!(Instant::now() < end, "no answer to {:?}", id);
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn rows(s: &Snapshot) -> (Option<String>, Option<String>) {
    let v = &s.mes[0].view;
    (v.program.as_ref().map(|p| p.scene.0.clone()), v.preview.as_ref().map(|p| p.scene.0.clone()))
}

fn id(s: &str) -> SceneId {
    SceneId(format!("video/{}", s))
}

/// Notes what is asked of the multiview's window: open and where, the test image's first line.
#[derive(Default)]
struct NotedWindows {
    shown: Mutex<Vec<(bool, WindowPlace)>>,
    identified: Mutex<Vec<Option<String>>>,
}

impl Windows for NotedWindows {
    fn window(&self, _: usize, _: WindowCommand) {}
    fn multiview(&self, open: bool, place: WindowPlace) {
        self.shown.lock().push((open, place));
    }
    fn identify_multiview(&self, asked: Option<IdentifyRequest>) {
        self.identified.lock().push(asked.map(|ask| ask.lines[0].clone()));
    }
    fn always_on_top(&self, _: AlwaysOnTop) {}
    fn display_rate(&self, _: usize, _: FrameRate) {}
    fn frame_rate(&self, _: usize, _: FrameRate) {}
    fn refresh_hz(&self, _: usize) -> f64 {
        0.0
    }
}

/// The multiview's window is an output: it goes to a display, gets a name (without moving), shows the test image and is
/// removed, all of it kept in show.json.
#[test]
fn the_multiview_is_routed() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let (show, _) = test_show();
    let windows = Arc::new(NotedWindows::default());
    let (sw, saved) = start_with_windows(&gl, show, vec![me("A")], windows.clone());
    let h = sw.handle();
    let snapshot = h.snapshot();
    assert_eq!((snapshot.outputs.routes.clone(), snapshot.outputs.multiview.open), (vec![Route::multiview()], true), "it floats from the start");
    h.send(InternalCommand::Displays(vec!["one".into(), "two".into()]));
    let on_1 = WindowPlace::Display(DisplayId(1));
    let route = |n: u64, routes: Vec<Route>| {
        let windows = routes.iter().enumerate().map(|(route, _)| WindowRequest { route, open: Some(true), place: Some(on_1) }).collect();
        h.send(Command::Outputs(OutputCommand::Route { id: RequestId(n), request: RouteRequest { routes, windows, frame_rate: None, trim: false } }));
        assert_eq!(answer(&h, RequestId(n), |s| s.answers.route.as_ref()).error, None);
    };
    route(1, vec![Route::multiview()]);
    route(2, vec![Route::multiview().with_name(OutputName::new("Desk"))]);
    assert_eq!(*windows.shown.lock(), [(true, on_1)], "a name moves nothing");
    assert_eq!(saved.saved().multiview, Some(MultiviewWindow { display: Some(DisplayId(1)), name: OutputName::new("Desk"), open: true }));
    let ask = IdentifyRequest { route: Route::multiview(), lines: ["Desk".into(), "HDMI".into()], flash: true };
    h.send(Command::Outputs(OutputCommand::Identify { outputs: vec![ask] }));
    route(3, vec![]);
    assert_eq!(*windows.identified.lock(), [Some("Desk".to_string())]);
    assert_eq!(windows.shown.lock().last(), Some(&(false, WindowPlace::Floating)), "removed");
    assert_eq!((saved.saved().multiview, h.snapshot().outputs.multiview.has), (None, false));
}

/// Before a display changes its mode every ME lets go of its window, and then goes on.
#[test]
fn mes_let_go_of_their_windows() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let (show, _) = test_show();
    let (sw, _) = start_show(&gl, show, vec![me("A"), me("B")]);
    assert!(sw.release_windows(&[0, 1]), "both answered");
    assert!(sw.release_windows(&[7]), "no such ME: nothing to wait for");
    let h = sw.handle();
    h.send(Command::Me(MeId(0), MeCommand::Cue { scene: id("01-red") }));
    until(&h, "cued afterwards", |s| rows(s).1.is_some());
}

/// Cue, CUT and AUTO as on an ATEM: after a take the old program sits on preview.
#[test]
fn cue_cut_auto() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let (sw, _) = start(&gl);
    let h = sw.handle();
    let some = |s: &str| Some(format!("video/{}", s));
    h.send(Command::Me(MeId(0), MeCommand::Cue { scene: id("01-red") }));
    until(&h, "cued", |s| rows(s).1 == some("01-red"));
    h.send(Command::Me(MeId(0), MeCommand::Cut));
    until(&h, "cut", |s| rows(s).0 == some("01-red"));
    h.send(Command::Me(MeId(0), MeCommand::Cue { scene: id("02-glow") }));
    until(&h, "cued", |s| rows(s).1 == some("02-glow") && s.mes[0].view.loading.is_empty());
    h.send(Command::Me(MeId(0), MeCommand::Auto));
    until(&h, "auto", |s| rows(s) == (some("02-glow"), some("01-red")));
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
    let level = |s: &Snapshot| s.state.controls(glow.as_str()).values().get("level").cloned();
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
        until(&h, "on program", |s| rows(s).0 == Some(format!("video/{}", scene)));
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
    let route = Route { sink: Sink::Syphon("timeline-dsk".into()), name: None, me: "A".into(), feed: Feed::Dsk(DskId(0)), ftb: true, trim: 1.0, open: true };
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

/// Another number of MEs is saved, and the switcher asks to start again with them; the show's frame rate is the
/// snapshot's.
#[test]
fn another_number_of_mes_restarts_it() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let (sw, saved) = start(&gl);
    let h = sw.handle();
    assert!(h.snapshot().outputs.show_mes.is_some());
    let ask = RequestId::fresh();
    h.send(Command::Outputs(OutputCommand::Route { id: ask, request: RouteRequest { routes: vec![], windows: vec![], frame_rate: Some(FrameRate::per_second(25)), trim: false } }));
    until(&h, "fps", |s| s.outputs.frame_rate == FrameRate::per_second(25));
    assert_eq!(sw.ending(), None);
    let mes = vec![edit(Some("A"), "A", 32, 18, None), edit(None, "B", 32, 18, None)];
    let ask = RequestId::fresh();
    h.send(Command::Show(ShowCommand::Mes { id: ask, mes: mes.clone() }));
    assert_eq!(answer(&h, ask, |s| s.answers.mes.as_ref()), Ok(()));
    assert_eq!(saved.saved().mes, Some(json!(mes)));
    assert_eq!(sw.ending(), Some(Ending::Restart));
    assert!(sw.rebuilt().is_empty());
}

/// A folder of scenes leaves the show and comes back while it plays: its scene stays on air. Not while a timeline of it
/// is on program.
#[test]
fn folders_come_and_go_on_air() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let (sw, _) = start_show(&gl, grouped_show(), vec![me("A")]);
    let h = sw.handle();
    let edit = |edit: GroupEdit| {
        let ask = RequestId::fresh();
        h.send(Command::Show(ShowCommand::Groups { id: ask, edit }));
        answer(&h, ask, |s| s.answers.groups.as_ref())
    };
    let program = |scene: &str| {
        h.send(Command::Me(MeId(0), MeCommand::Program { scene: scene.into() }));
        until(&h, scene, |s| rows(s).0.as_deref() == Some(scene));
    };
    let scenes = || h.snapshot().scenes.iter().map(|scene| scene.id.clone()).collect::<Vec<_>>();
    let remove = || GroupEdit::Remove { folder: "songs".into() };
    program("songs/02-timeline");
    assert!(edit(remove()).unwrap_err().contains("on air"));
    program("songs/01-red");
    assert_eq!(edit(remove()), Ok(()));
    assert_eq!((scenes(), h.snapshot().timelines.len()), (vec!["video/01-red".to_string()], 0));
    std::thread::sleep(Duration::from_millis(300));
    let now = h.snapshot();
    assert_eq!((rows(&now).0.as_deref(), now.mes[0].view.error.clone()), (Some("songs/01-red"), None), "still on air");
    assert!(edit(GroupEdit::Remove { folder: "video".into() }).unwrap_err().contains("no scene left"));
    assert_eq!(edit(GroupEdit::Add { name: "songs".into(), folder: "/test/songs".into() }), Ok(()));
    assert_eq!((scenes().len(), sw.ending()), (3, None));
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
    let ask = RequestId::fresh();
    h.send(Command::Outputs(OutputCommand::Route { id: ask, request: RouteRequest { routes: vec![route], windows: vec![], frame_rate: None, trim: false } }));
    assert_eq!(answer(&h, ask, |s| s.answers.route.as_ref()).error, None);
    h.send(Command::Me(MeId(0), MeCommand::Brightness { brightness: Brightness::new(0.5) }));
    h.send(Command::Me(MeId(0), MeCommand::Cue { scene: id("01-red") }));
    until(&h, "cued", |s| rows(s).1 == Some("video/01-red".into()));
    let frames = sw.mes()[0].frames.clone();
    let mes = vec![edit(Some("A"), "WALL", 48, 16, Some(1))];
    let ask = RequestId::fresh();
    h.send(Command::Show(ShowCommand::Mes { id: ask, mes: mes }));
    assert_eq!(answer(&h, ask, |s| s.answers.mes.as_ref()), Ok(()));
    assert_eq!(sw.ending(), None, "no restart");
    assert_eq!(sw.rebuilt(), [0]);
    assert!(sw.rebuilt().is_empty(), "said once");
    let me = &sw.mes()[0];
    assert_eq!((me.name.as_str(), me.frames.width, me.frames.height), ("WALL", 48, 16));
    assert!(!Arc::ptr_eq(&frames, &me.frames), "new frames");
    until(&h, "rebuilt", |s| s.mes[0].name == "WALL" && s.mes[0].size == (48, 16) && s.mes[0].view.dsks.len() == 1 && rows(s).1 == Some("video/01-red".into()));
    let s = h.snapshot();
    assert_eq!(s.outputs.routes[0].me, "WALL", "the route follows the name");
    assert_eq!((s.state.on_air("WALL").brightness.get(), s.state.on_air("A").brightness.get()), (0.5, 1.0));
    assert_eq!(saved.read().unwrap().mes[0].name, "WALL");
    // it runs: cut what came back on preview
    h.send(Command::Me(MeId(0), MeCommand::Cut));
    until(&h, "cut", |s| rows(s).0 == Some("video/01-red".into()));
    // the same settings again: nothing is started again
    let ask = RequestId::fresh();
    h.send(Command::Show(ShowCommand::Mes { id: ask, mes: vec![edit(Some("WALL"), "WALL", 48, 16, Some(1))] }));
    assert_eq!(answer(&h, ask, |s| s.answers.mes.as_ref()), Ok(()));
    assert!(sw.rebuilt().is_empty());
}

/// Answers come out in the snapshot: every handle sees the same one, the latest per kind.
#[test]
fn every_handle_sees_the_answer() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let (sw, _) = start(&gl);
    let (h, other) = (sw.handle(), sw.handle());
    let refused = RequestId::fresh();
    h.send(Command::Outputs(OutputCommand::Route { id: refused, request: RouteRequest { routes: vec![], windows: vec![], frame_rate: Some(FrameRate::per_second(500)), trim: false } }));
    let mine = answer(&h, refused, |s| s.answers.route.as_ref());
    assert!(mine.error.as_ref().is_some_and(|e| e.contains("1 to 240")), "{:?}", mine);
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
    let show = pair_show();
    let (sw, _) = start_show(&gl, show.clone(), vec![me("A"), me("B"), me("C")]);
    let h = sw.handle();
    let (first, second) = (id("01-pair"), id("02-pair"));
    let color = |c: [f64; 4]| SceneCommand::SetValue { name: "colB".into(), value: ParamValue::Color(c) };
    let keep = |on: bool| h.send(Command::Me(MeId(0), MeCommand::KeepColors { on }));
    h.send(Command::Scene(first.clone(), color([0.0, 0.0, 1.0, 1.0])));
    h.send(Command::Me(MeId(0), MeCommand::Program { scene: first.clone() }));
    h.send(Command::Me(MeId(1), MeCommand::Program { scene: second.clone() }));
    until(&h, "on air", |s| s.mes[..2].iter().all(|me| me.view.program.is_some()));
    h.send(Command::Me(MeId(0), MeCommand::Cue { scene: second.clone() }));
    until(&h, "cued", |s| rows(s).1 == Some(second.0.clone()));
    // which colours the running copies of the second scene show (0 or 1: the part is lit)
    let shown = || {
        let mut colors: Vec<_> = show.sources.running(second.as_str()).iter().map(|copy| read_pixel(&gl, copy, 2, (4, 4))).map(|[r, g, b, _]| [r, g, b].map(|part| (part > 64) as u8)).collect();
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
    until(&h, "kept", |s| s.per_frame.palette("A").is_some() && s.per_frame.palette("B").is_none());
    shows("a copy of its own, in the program's colour", &[blue, green]);
    h.send(Command::Scene(second.clone(), color([0.5, 0.0, 0.0, 1.0])));
    shows("the kept colour changed, on this ME", &[green, red]);
    until(&h, "seen", |s| s.info[1].animation_values.get("colB").and_then(|value| value.as_color()).is_some_and(|c| c[0] > 0.4 && c[1] < 0.1));
    assert!(show.state.values(second.as_str()).is_empty(), "the scene's own colours stay");
    until(&h, "the first too", |s| s.info[0].animation_values.get("colB") == Some(&ParamValue::Color([0.5, 0.0, 0.0, 1.0])));
    // taken, the first one changed on preview, taken, and back: always the colour set last
    h.send(Command::Me(MeId(0), MeCommand::Cut));
    until(&h, "taken", |s| rows(s) == (Some(second.0.clone()), Some(first.0.clone())));
    h.send(Command::Scene(first.clone(), color([0.0, 0.0, 1.0, 1.0])));
    shows("changed on preview: on program too", &[blue, green]);
    h.send(Command::Me(MeId(0), MeCommand::Cut));
    until(&h, "back", |s| rows(s) == (Some(first.0.clone()), Some(second.0.clone())));
    h.send(Command::Scene(first.clone(), SceneCommand::Hue { name: "colB".into(), pos: 0.1 }));
    shows("changed on program: on preview too", &[green, red]);
    keep(false);
    shows("each in its own again", &[green, green]);
    // with nothing on air: the colours of the next scene that has some
    h.send(Command::Me(MeId(2), MeCommand::KeepColors { on: true }));
    until(&h, "waits", |s| s.per_frame.keeps_colors("C") == KeepsColors::Waiting);
    h.send(Command::Me(MeId(2), MeCommand::Program { scene: first.clone() }));
    until(&h, "has them", |s| s.per_frame.keeps_colors("C") == KeepsColors::On);
}
