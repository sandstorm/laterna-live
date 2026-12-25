//! The switcher's outputs, tested on a running show: windows (surfaces without a window stand in for them), the
//! multiview on several outputs, what a routing changes at once and what it needs a new start for.

use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_base_gl::{self as gl, OffscreenGlContext};
use laterna_core::api::answer::RequestId;
use laterna_core::api::command::{Command, InternalCommand, NewRouting, OutputCommand, RouteAnswer, RouteRequest, RoutingRevision};
use laterna_show_mixing::{Brightness, MeCommand};
use laterna_core::show::routing::me_edit::{DskCount, MeEdit, PictureSide};
use laterna_show_types::ids::MeId;
use laterna_core::api::handle::SwitcherHandle;
use laterna_core::ports::{ConfigStore, ShownWindow, Windows, WindowUse};
use laterna_core::show::config::MeSpec;
use laterna_core::show::routing::display::DisplayId;
use laterna_core::show::routing::output_window::{OutputWindow, WindowId};
use laterna_core::show::routing::restart::Restart;
use laterna_core::show::routing::route::{OutputName, Route, Sink};
use laterna_core::show::routing::section::Section;
use laterna_core::show::settings::{FullScreen, KeepAfloat, Open};
use laterna_core::show::routing::surface::{Surface, SurfaceId, SurfaceName};
use parking_lot::Mutex;

use crate::clock::FrameRate;
use crate::outputs::PresentedWindow;
use crate::testing::{recorded, test_show, CARD_SIZE};
use super::tests::{answer, id, me, start_with_windows, until};
use super::{Ending, Switcher};

/// Notes the windows the show wants open.
#[derive(Default)]
struct NotedWindows(Mutex<Vec<ShownWindow>>);

impl NotedWindows {
    fn now(&self) -> Vec<ShownWindow> {
        self.0.lock().clone()
    }

    fn until(&self, what: &str, ok: impl Fn(&[ShownWindow]) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !ok(&self.now()) {
            assert!(Instant::now() < end, "{}: {:?}", what, self.now());
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Windows for NotedWindows {
    fn show(&self, windows: Vec<ShownWindow>) {
        *self.0.lock() = windows;
    }
    fn display_rate(&self, _: WindowId, _: FrameRate) {}
    fn refresh_hz(&self, _: WindowId) -> f64 {
        0.0
    }
}

fn window(id: u32) -> OutputWindow {
    OutputWindow::new(WindowId(id))
}

/// Window `id` full screen on `display`.
fn full(id: u32, display: usize) -> OutputWindow {
    OutputWindow { display: Some(DisplayId(display)), full_screen: FullScreen(true), ..window(id) }
}

fn of_a(window: OutputWindow) -> Route {
    Route::program(Sink::Window(window), &"A".into())
}

/// The multiview as the show starts with it.
fn floating() -> Route {
    Route::floating_multiview(WindowId(1))
}

fn ask(h: &SwitcherHandle, request: RouteRequest) -> RouteAnswer {
    let ask = RequestId::fresh();
    h.send(Command::Outputs(OutputCommand::Route { id: ask, request }));
    // (which revision it is: only where a test looks at it)
    match answer(h, ask, |s| s.answers.route.as_ref()) {
        RouteAnswer::Applied { saved, .. } => RouteAnswer::Applied { saved, revision: Default::default() },
        other => other,
    }
}

/// Why it is refused.
fn refusal(h: &SwitcherHandle, request: RouteRequest) -> String {
    match ask(h, request) {
        RouteAnswer::Refused { error } => error,
        other => panic!("not refused: {:?}", other),
    }
}

fn routes(routes: Vec<Route>) -> NewRouting {
    NewRouting { routes, ..Default::default() }
}

fn live(shown: Vec<Route>) -> RouteRequest {
    RouteRequest::Apply(routes(shown))
}

fn applied() -> RouteAnswer {
    RouteAnswer::Applied { saved: true, revision: Default::default() }
}

/// ME `was` with these settings from now on (None: a new one).
fn edit(was: Option<&str>, name: &str, width: i32) -> MeEdit {
    MeEdit { was: was.map(|was| was.into()), name: name.into(), width: PictureSide::new(width), height: PictureSide::new(18), dsks: DskCount::new(2), frame_rate: None }
}

/// The routing, for these MEs.
fn for_mes(shown: Vec<Route>, mes: Vec<MeEdit>) -> NewRouting {
    NewRouting { mes: Some(mes), ..routes(shown) }
}

/// A window of its own making in place of `id`, presented to from now on.
fn open_window(sw: &Switcher, gl: &OffscreenGlContext, id: u32) -> Arc<PresentedWindow> {
    let window = Arc::new(PresentedWindow::new(gl.create_offscreen_surface((32, 18)).unwrap(), None));
    window.set_size(32, 18);
    sw.present_window(WindowId(id), window.clone());
    window
}

/// The windows' pixels in the middle, once `wanted`: they are let go for each look, and given back.
fn until_pixels(sw: &Switcher, gl: &OffscreenGlContext, windows: &[(u32, &Arc<PresentedWindow>)], what: &str, wanted: &[[u8; 3]]) {
    let ids: Vec<WindowId> = windows.iter().map(|(id, _)| WindowId(*id)).collect();
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        assert!(sw.release_windows(&ids), "let go");
        let seen: Vec<[u8; 3]> = windows.iter().map(|(_, window)| gl.read_offscreen_surface(&window.surface, (16, 9))).map(|[r, g, b, _]| [r, g, b]).collect();
        if seen == wanted {
            return;
        }
        assert!(Instant::now() < end, "{}: {:?}, not {:?}", what, seen, wanted);
        windows.iter().for_each(|(id, window)| sw.present_window(WindowId(*id), (*window).clone()));
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// An ME presents to both its windows; one moves to another ME, the other stays when the ME is started again.
#[test]
fn an_me_has_several_windows() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let windows = Arc::new(NotedWindows::default());
    let (sw, saved) = start_with_windows(&gl, test_show(), vec![me("A"), me("B")], windows.clone());
    let h = sw.handle();
    h.send(Command::Me(MeId(0), MeCommand::Program { scene: id("01-red") }));
    until(&h, "on air", |s| s.mes[0].view.program.is_some());
    let routes = vec![of_a(window(2)), of_a(window(3)).with_name(OutputName::new("Wall")), floating()];
    assert_eq!(ask(&h, live(routes.clone())), applied());
    assert_eq!(saved.saved().routes, Some(routes.clone()));
    windows.until("three", |shown| shown.len() == 3);
    let shown = windows.now();
    assert_eq!([shown[0].title.as_str(), shown[1].title.as_str()], ["Laterna Live — A window 2", "Laterna Live — Wall"]);
    assert_eq!((shown[0].size, shown[0].shows, shown[2].shows), ((32, 18), WindowUse::Program, WindowUse::Multiview));
    let (second, third) = (open_window(&sw, &gl, 2), open_window(&sw, &gl, 3));
    let (red, black) = ([255, 0, 0], [0, 0, 0]);
    until_pixels(&sw, &gl, &[(2, &second), (3, &third)], "both", &[red, red]);
    sw.present_window(WindowId(2), second.clone());
    sw.present_window(WindowId(3), third.clone());
    // window 3 to B, which shows nothing
    assert_eq!(ask(&h, live(vec![of_a(window(2)), Route::program(Sink::Window(window(3)), &"B".into()), floating()])), applied());
    until_pixels(&sw, &gl, &[(2, &second), (3, &third)], "one moved", &[red, black]);
    sw.present_window(WindowId(2), second.clone());
    // A started again with another size: its window has its picture again
    let now = h.snapshot().outputs.routes.clone();
    assert_eq!(ask(&h, RouteRequest::ApplyWithRestart(for_mes(now, vec![edit(Some("A"), "A", 64), edit(Some("B"), "B", 32)]))), applied());
    windows.until("its new shape", |shown| shown[0].size == (64, 18));
    until_pixels(&sw, &gl, &[(2, &second)], "after the start", &[red]);
}

/// Before a display changes its mode every thread lets go of the windows, and then goes on; windows nobody has are
/// not waited for.
#[test]
fn windows_are_let_go() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let (sw, _) = start_with_windows(&gl, test_show(), vec![me("A"), me("B")], Arc::new(NotedWindows::default()));
    let h = sw.handle();
    assert_eq!(ask(&h, live(vec![of_a(window(2)), floating()])), applied());
    let (multiview, of_me) = (open_window(&sw, &gl, 1), open_window(&sw, &gl, 2));
    std::thread::sleep(Duration::from_millis(200));
    assert!(sw.release_windows(&[WindowId(1), WindowId(2)]), "all answered");
    assert_eq!((Arc::strong_count(&multiview), Arc::strong_count(&of_me)), (1, 1), "nobody holds them");
    assert!(sw.release_windows(&[WindowId(7)]));
    h.send(Command::Me(MeId(0), MeCommand::Cue { scene: id("01-red") }));
    until(&h, "cued afterwards", |s| s.mes[0].view.preview.is_some());
}

/// Two devices edit the routing: the one that edited an older one is refused and says so; an adjustment is not checked, and a
/// window opened at the computer is a new routing too.
#[test]
fn a_routing_from_an_older_one_is_refused() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let (sw, _) = start_with_windows(&gl, test_show(), vec![me("A")], Arc::new(NotedWindows::default()));
    let h = sw.handle();
    let loaded = h.snapshot().outputs.revision;
    let from = |revision: RoutingRevision, shown: Vec<Route>| RouteRequest::Apply(NewRouting { revision: Some(revision), ..routes(shown) });
    assert_eq!(ask(&h, from(loaded, vec![of_a(window(2)), floating()])), applied(), "the first device");
    assert_eq!(ask(&h, from(loaded, vec![of_a(window(3)), floating()])), RouteAnswer::Stale);
    let now = h.snapshot().outputs.revision;
    assert_eq!(now, loaded.next());
    assert_eq!(ask(&h, RouteRequest::Adjust { routes: vec![of_a(window(2)), floating()] }), applied());
    assert_eq!(h.snapshot().outputs.revision, now, "an adjustment keeps it");
    h.send(Command::Outputs(OutputCommand::ShowWindow { me: MeId(0), open: Open(false) }));
    until(&h, "closed at the computer", |s| s.outputs.revision != now);
    assert_eq!(ask(&h, from(now, vec![of_a(window(2)), floating()])), RouteAnswer::Stale);
}

/// The multiview goes to a Syphon server and, letterboxed to its size, to a card, beside its window; it can be captured
/// without any of them.
#[test]
fn the_multiview_goes_to_several_outputs() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let (sw, _) = start_with_windows(&gl, test_show(), vec![me("A")], Arc::new(NotedWindows::default()));
    let h = sw.handle();
    let card = Route::multiview(Sink::DeckLink("multiview-card:1080p50:fill".into()));
    let shown = vec![floating(), card.clone(), Route::multiview(Sink::Syphon("multiview".into()))];
    assert_eq!(ask(&h, live(shown.clone())), RouteAnswer::NeedsRestart { restart: Restart::Show }, "a DeckLink output");
    assert!(recorded("multiview").is_empty(), "nothing of it was done");
    // (as the show has it after its new start)
    assert_eq!(crate::outputs::apply_routes(&sw.presenters(), &shown), Ok(()));
    let end = Instant::now() + Duration::from_secs(20);
    while recorded("multiview").is_empty() || recorded("multiview-card:1080p50:fill").is_empty() {
        assert!(Instant::now() < end, "no frames");
        std::thread::sleep(Duration::from_millis(20));
    }
    let captured = sw.capture_multiview().recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(captured.rgba.len(), (captured.width * captured.height * 4) as usize);
    assert_eq!(recorded("multiview").last().unwrap().1.len(), captured.rgba.len(), "Syphon: at its own size");
    let on_card = recorded("multiview-card:1080p50:fill").last().unwrap().1.clone();
    assert_eq!(on_card.len(), (CARD_SIZE.0 * CARD_SIZE.1 * 4) as usize);
    let pixel = |x: i32, y: i32| -> [u8; 4] { on_card[((y * CARD_SIZE.0 + x) * 4) as usize..][..4].try_into().unwrap() };
    // one ME: wider than the card, so the bars are above and below
    let height = CARD_SIZE.0 * captured.height as i32 / captured.width as i32;
    let bar = (CARD_SIZE.1 - height) / 2;
    assert!(bar > 1, "{} {}", captured.width, captured.height);
    let black = [0, 0, 0, 255];
    let row = |y: i32| (0..CARD_SIZE.0).map(|x| pixel(x, y)).collect::<Vec<_>>();
    assert!((0..bar - 1).chain(CARD_SIZE.1 - bar + 1..CARD_SIZE.1).all(|y| row(y).iter().all(|pixel| *pixel == black)), "bars");
    assert_ne!(pixel(0, CARD_SIZE.1 / 2), black, "the ME's stripe at the left edge");
    assert!(h.snapshot().outputs.multiview.down.is_empty());
}

/// The windows' own commands are changes of the routing: closed, open, full screen, a new one.
#[test]
fn keys_act_on_an_mes_first_window() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let windows = Arc::new(NotedWindows::default());
    let (sw, saved) = start_with_windows(&gl, test_show(), vec![me("A")], windows.clone());
    let h = sw.handle();
    windows.until("the multiview", |shown| shown.len() == 1 && shown[0].window.keep_afloat == KeepAfloat(true));
    h.send(InternalCommand::Displays(vec!["one".into(), "two".into()]));
    let show = |open| h.send(Command::Outputs(OutputCommand::ShowWindow { me: MeId(0), open: Open(open) }));
    let full_screen = |on| h.send(Command::Outputs(OutputCommand::Fullscreen { me: MeId(0), on: FullScreen(on) }));
    let has = |what: &str, wanted: &[OutputWindow]| windows.until(what, |shown| shown.iter().map(|shown| shown.window).collect::<Vec<_>>() == wanted);
    let multiview = *floating().sink.window().unwrap();
    show(false);
    full_screen(true);
    has("a new one, on the free display", &[multiview, full(2, 1)]);
    full_screen(false);
    has("windowed on it", &[multiview, OutputWindow { full_screen: FullScreen(false), ..full(2, 1) }]);
    show(false);
    has("closed", &[multiview]);
    full_screen(true);
    has("open again", &[multiview, full(2, 1)]);
    h.send(InternalCommand::WindowClosed(WindowId(2)));
    h.send(InternalCommand::WindowClosed(WindowId(1)));
    has("both closed by hand", &[]);
    until(&h, "kept, switched off", |s| s.outputs.routes == [floating().with_open(Open(false)), of_a(full(2, 1)).with_open(Open(false))]);
    let end = Instant::now() + Duration::from_secs(20);
    while saved.saved().routes.as_ref() != Some(&h.snapshot().outputs.routes) {
        assert!(Instant::now() < end, "saved: {:?}", saved.saved().routes);
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// What needs a new start is refused, until the operator asks for that: then it is saved and the show ends to start again.
#[test]
fn drastic_changes_start_the_show_again() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let (sw, saved) = start_with_windows(&gl, test_show(), vec![me("A")], Arc::new(NotedWindows::default()));
    let h = sw.handle();
    h.send(InternalCommand::Displays(vec!["one".into(), "two".into()]));
    assert_eq!(ask(&h, live(vec![of_a(full(2, 1)), floating()])), applied(), "a new full screen window: at once");
    let moved = routes(vec![of_a(full(2, 0)), floating()]);
    let needs_restart = RouteAnswer::NeedsRestart { restart: Restart::Show };
    assert_eq!(ask(&h, RouteRequest::Apply(moved.clone())), needs_restart, "the display of a full screen window");
    assert_eq!(ask(&h, RouteRequest::Check(moved.clone())), needs_restart, "only asked");
    assert_eq!(ask(&h, RouteRequest::Check(routes(vec![floating()]))), RouteAnswer::Live, "it could be done at once, but is not");
    let faster = NewRouting { frame_rate: Some(FrameRate::per_second(25)), ..routes(vec![of_a(full(2, 1)), floating()]) };
    assert_eq!(ask(&h, RouteRequest::Apply(faster.clone())), needs_restart, "the show's frame rate");
    let clash = live(vec![of_a(full(2, 1)), Route::multiview(Sink::Window(full(1, 1)))]);
    assert!(refusal(&h, clash).contains("display 2 already shows A window 2"));
    assert_eq!((sw.ending(), h.snapshot().outputs.routes.clone()), (None, vec![of_a(full(2, 1)), floating()]), "all as before");
    let both = NewRouting { frame_rate: faster.frame_rate, ..moved.clone() };
    assert_eq!(ask(&h, RouteRequest::ApplyWithRestart(both)), RouteAnswer::Restarting);
    assert_eq!((saved.saved().routes, saved.saved().frame_rate), (Some(moved.routes), faster.frame_rate));
    assert_eq!(sw.ending(), Some(Ending::Restart));
}

/// One ME gets another name and size, its outputs sections that fit it, and a new output elsewhere: one request, saved as one. Only
/// that ME starts again.
#[test]
fn one_me_changes_with_its_sections() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let windows = Arc::new(NotedWindows::default());
    let (sw, saved) = start_with_windows(&gl, test_show(), vec![me("A"), me("B")], windows.clone());
    let h = sw.handle();
    h.send(Command::Me(MeId(0), MeCommand::Program { scene: id("01-red") }));
    until(&h, "on air", |s| s.mes[0].view.program.is_some());
    assert_eq!(ask(&h, live(vec![of_a(window(2)), floating()])), applied());
    let of_b = sw.mes()[1].frames.clone();
    let wall = |section: (i32, i32)| Route { section: Some(Section::whole(section)), surface: Some(SurfaceId(1)), ..Route::program(Sink::Window(window(2)), &"WALL".into()) };
    let routes = vec![wall((64, 18)), Route::program(Sink::Window(window(3)), &"B".into()), floating()];
    let mes = vec![edit(Some("A"), "WALL", 64), edit(Some("B"), "B", 32)];
    let surfaces = vec![Surface { id: SurfaceId(1), name: SurfaceName("Wall".into()), me: "WALL".into(), feed: Default::default() }];
    let asked = NewRouting { surfaces: Some(surfaces.clone()), ..for_mes(routes.clone(), mes.clone()) };
    let before = saved.read().unwrap();
    let needs_restart = RouteAnswer::NeedsRestart { restart: Restart::Me(MeId(0)) };
    assert_eq!(ask(&h, RouteRequest::Apply(asked.clone())), needs_restart);
    assert_eq!(ask(&h, RouteRequest::Check(asked.clone())), needs_restart);
    assert!(refusal(&h, RouteRequest::ApplyWithRestart(NewRouting { routes: vec![of_a(window(2))], ..asked.clone() })).contains('A'), "its name is another then");
    assert_eq!((saved.saved().mes, saved.read().unwrap().mes, h.snapshot().mes[0].name.clone()), (None, before.mes, "A".into()), "all as before");
    assert_eq!(ask(&h, RouteRequest::ApplyWithRestart(asked)), applied());
    assert_eq!((sw.ending(), sw.mes()[0].name.as_str()), (None, "WALL"));
    assert!(Arc::ptr_eq(&of_b, &sw.mes()[1].frames), "B goes on");
    assert_eq!((h.snapshot().outputs.routes.clone(), saved.saved().routes, saved.saved().mes), (routes.clone(), Some(routes), Some(mes)));
    assert_eq!((h.snapshot().outputs.surfaces.clone(), saved.saved().surfaces), (surfaces.clone(), Some(surfaces)));
    windows.until("the new output too", |shown| shown.len() == 3 && shown[0].size == (64, 18));
    until(&h, "on air again", |s| s.mes[0].name == "WALL" && s.mes[0].view.program.is_some());
}

/// Two MEs change, one comes, or the frame rate too: all of it is saved as one, and the show starts again once.
#[test]
fn more_than_one_me_starts_the_show_again() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let alone = || edit(Some("A"), "WALL", 64);
    let rate = FrameRate::per_second(25);
    for (mes, frame_rate) in [(vec![alone(), edit(Some("B"), "B", 64)], None), (vec![alone(), edit(Some("B"), "B", 32), edit(None, "C", 32)], None), (vec![alone()], None), (vec![alone(), edit(Some("B"), "B", 32)], Some(rate))] {
        let (sw, saved) = start_with_windows(&gl, test_show(), vec![me("A"), me("B")], Arc::new(NotedWindows::default()));
        let h = sw.handle();
        let frames = sw.mes()[0].frames.clone();
        h.send(Command::Me(MeId(0), MeCommand::Brightness { brightness: Brightness::new(0.5) }));
        let routes = vec![Route::program(Sink::Window(window(2)), &"WALL".into()), floating()];
        let asked = NewRouting { frame_rate, ..for_mes(routes.clone(), mes.clone()) };
        assert_eq!(ask(&h, RouteRequest::ApplyWithRestart(asked)), RouteAnswer::Restarting);
        assert_eq!((sw.ending(), Arc::ptr_eq(&frames, &sw.mes()[0].frames)), (Some(Ending::Restart), true), "nothing starts again in place");
        assert_eq!((saved.saved().routes, saved.saved().mes, saved.saved().frame_rate), (Some(routes), Some(mes), frame_rate));
        assert_eq!(h.snapshot().state.on_air(&"WALL".into()).brightness.get(), 0.5, "what is kept of it follows its name");
    }
}

/// An ME that does not start with its new settings runs again as it was, and nothing of the request stays.
#[test]
fn an_me_that_does_not_start_goes_back() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let (sw, saved) = start_with_windows(&gl, test_show(), vec![me("A")], Arc::new(NotedWindows::default()));
    let h = sw.handle();
    let routes = vec![of_a(window(2)), floating()];
    assert_eq!(ask(&h, live(routes.clone())), applied());
    saved.set_saved_width(PictureSide::new(10_000_000));
    let huge = for_mes(vec![Route::program(Sink::Window(window(2)), &"WALL".into()), floating()], vec![edit(Some("A"), "WALL", 64)]);
    assert!(refusal(&h, RouteRequest::ApplyWithRestart(huge)).contains("all is as before"));
    assert_eq!((sw.ending(), sw.mes()[0].name.as_str(), h.snapshot().outputs.routes.clone()), (None, "A", routes));
    assert_eq!(saved.read().unwrap().mes[0].name, "A");
    h.send(Command::Me(MeId(0), MeCommand::Program { scene: id("01-red") }));
    until(&h, "it plays", |s| s.mes[0].view.program.is_some());
}

/// The delay test: the output is white in single frames a second apart (over its black program), the others are not.
#[test]
fn a_delay_test_flashes_one_output() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let (tested, other) = (Route::program(Sink::Syphon("delay-test".into()), &"A".into()), Route::program(Sink::Syphon("delay-other".into()), &"A".into()));
    let (sw, _) = start_with_windows(&gl, test_show(), vec![MeSpec { routes: vec![tested.clone(), other], ..me("A") }], Arc::new(NotedWindows::default()));
    let h = sw.handle();
    until(&h, "frames", |_| recorded("delay-test").len() > 5);
    h.send(Command::Outputs(OutputCommand::DelayTest { output: tested }));
    std::thread::sleep(Duration::from_millis(9500));
    let white = |name: &str| -> Vec<u64> {
        let frames = recorded(name);
        frames.iter().filter(|(_, rgba)| rgba.chunks_exact(4).all(|px| px[..3] == [255, 255, 255])).map(|(i, _)| *i).collect()
    };
    let flashed = white("delay-test");
    // (a frame the busy test machine drops misses its flash)
    assert!((6..=8).contains(&flashed.len()), "{flashed:?}");
    assert!(flashed.windows(2).all(|pair| pair[1] - pair[0] >= 25), "one frame each, a second apart (30 fps): {flashed:?}");
    assert!(white("delay-other").is_empty());
}
