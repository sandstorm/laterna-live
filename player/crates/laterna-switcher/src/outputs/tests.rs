//! The outputs' tests: failing outputs, cards back by themselves, a routing that moves outputs between MEs.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use laterna_base_gl::{self as gl, OffscreenGlContext, Picture};
use laterna_core::api::command::IdentifyRequest;
use laterna_core::api::me_view::RetryIn;
use laterna_core::ports::{Output, OutputError};
use laterna_core::show::config::{MeConfig, MeSpec};
use laterna_core::show::routing::me_edit::PictureSide;
use laterna_core::show::routing::route::{Feed, OutputName, Route, Shown, Sink, SyphonName};
use laterna_core::show::settings::FadesWithFtb;
use laterna_core::show::routing::section::{Angle, Section};
use laterna_show_mixing::Brightness;
use laterna_core::testing::{capture_log, log_lines};
use parking_lot::Mutex;

use crate::clock::{Clock, FrameRate};
use crate::me::{start, MeSettings};
use crate::me::tests::test_show;
use crate::testing::{recorded, recording_outputs};
use super::{apply_routes, retry_outputs, OutputsCmd};

/// Recording outputs, except these Syphon names: "missing" does not open, "fails" and "panics" are `Failing`.
fn outputs(routes: &[Route]) -> Result<Vec<Box<dyn Output>>, OutputError> {
    routes
        .iter()
        .map(|r| match &r.sink {
            Sink::Syphon(n) if n.0 == "missing" => Err(OutputError::Retry("no such output".into())),
            Sink::Syphon(n) if n.0 == "fails" || n.0 == "panics" => Ok(Box::new(Failing(n.0 == "panics")) as Box<dyn Output>),
            _ => Ok(recording_outputs(std::slice::from_ref(r))?.remove(0)),
        })
        .collect()
}

fn has(name: &str, frame: u64) -> bool {
    recorded(name).iter().any(|(i, _)| *i == frame)
}

/// Frames 5 to 8 fail: with an error, or with a panic.
struct Failing(bool);
impl Output for Failing {
    fn present(&mut self, _: &OffscreenGlContext, _: &Picture, index: u64) -> Result<(), OutputError> {
        match (5..=8).contains(&index) {
            true if self.0 => panic!("test output"),
            true => Err(OutputError::Retry("cable out".into())),
            false => Ok(()),
        }
    }
    fn frame_rate(&self) -> Option<FrameRate> {
        Some(FrameRate::per_second(40))
    }
}

/// An output that fails is closed and reported; the ME goes on with the others at the failed one's frame rate, and
/// a routing that only changes a trim does not touch it. A crash in the ME's own frame costs that frame.
#[test]
fn an_me_survives_failing_outputs() {
    let _gl = gl::TEST_LOCK.lock();
    let route = |sink| Route::program(sink, &"A".into());
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    for name in ["fails", "panics"] {
        let dir = format!("failing-{}", name);
        let routes = vec![route(Sink::Syphon(SyphonName(name.into()))), route(Sink::Syphon(SyphonName(dir.clone())))];
        let config = MeConfig { width: PictureSide::new(32), height: PictureSide::new(18), ..Default::default() };
        let settings = MeSettings { transition_rate: Default::default(), frame_rate: crate::clock::FrameRate::per_second(10), vsync: false, show: test_show().for_me(&"A".into()), clock: Default::default(), clock_role: crate::clock::ClockRole::Leader, reader: 0, presented_windows: Default::default() };
        let spec = MeSpec { name: "A".into(), config, routes: routes.clone() };
        let a = start(spec, gl.share_group(), settings, Arc::new(outputs)).unwrap();
        std::thread::sleep(Duration::from_millis(1000));
        let v = a.view();
        assert_eq!(v.error, None, "{}: it goes on", name);
        assert_eq!(v.frame_rate, FrameRate::per_second(40), "{}: at the same frame rate", name);
        assert_eq!(v.warnings.len(), 1, "{}: {:?}", name, v.warnings);
        assert!(has(&dir, 9), "{}: the other output goes on", name);
        if name == "panics" {
            assert!(v.down.is_empty());
            assert!(v.warnings[0].contains("test output"), "{:?}", v.warnings);
            continue;
        }
        assert_eq!(v.down, [(routes[0].clone(), "cable out".to_string())]);
        assert!(has(&dir, 5), "the others get the frame that failed");
        let mes = vec![a.presenter()];
        let trimmed = vec![Route { trim: Brightness::new(0.5), ..routes[0].clone() }, routes[1].clone()];
        apply_routes(&mes, &trimmed).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(a.view().down[0].0, trimmed[0], "still down, with its new trim");
        // opened again: it works (its bad frames are over); the other output is not touched
        retry_outputs(&mes).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        assert!(a.view().warnings.is_empty(), "back");
        // one that does not open is down too, and keeps no other from opening
        let more = format!("{}-more", dir);
        let unopened = vec![routes[0].clone(), route(Sink::Syphon("missing".into())), route(Sink::Syphon(SyphonName(more.clone())))];
        assert!(apply_routes(&mes, &unopened).unwrap_err().contains("no such output"));
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(a.view().down, [(unopened[1].clone(), "no such output".to_string())]);
        assert!(!recorded(&more).is_empty());
        apply_routes(&mes, &routes[1..]).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        assert!(a.view().warnings.is_empty(), "no longer routed: no longer missed");
    }
}

/// Another name for an output: the output goes on, opened once.
#[test]
fn a_name_does_not_reopen_an_output() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let opened = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = opened.clone();
    let make = move |routes: &[Route]| {
        count.fetch_add(routes.len(), Ordering::SeqCst);
        if routes.iter().any(|r| r.sink == Sink::Syphon("missing".into())) {
            return Err(OutputError::GiveUp("no such output".into()));
        }
        Ok(routes.iter().map(|_| Box::new(Card(false)) as Box<dyn Output>).collect())
    };
    let route = |sink: &str| Route::program(Sink::Syphon(sink.into()), &"A".into());
    let config = MeConfig { width: PictureSide::new(32), height: PictureSide::new(18), ..Default::default() };
    let settings = MeSettings { transition_rate: Default::default(), frame_rate: FrameRate::per_second(30), vsync: false, show: test_show().for_me(&"A".into()), clock: Default::default(), clock_role: crate::clock::ClockRole::Leader, reader: 0, presented_windows: Default::default() };
    let a = start(MeSpec { name: "A".into(), config, routes: vec![route("named")] }, gl.share_group(), settings, Arc::new(make)).unwrap();
    let named = |sink: &str, name: &str| route(sink).with_name(OutputName::new(name));
    let mes = vec![a.presenter()];
    apply_routes(&mes, &[named("named", "Beamer")]).unwrap();
    assert_eq!(opened.load(Ordering::SeqCst), 1);
    // one that is down keeps its error, under its new name
    let _ = apply_routes(&mes, &[named("named", "Beamer"), route("missing")]);
    let tried = opened.load(Ordering::SeqCst);
    let _ = apply_routes(&mes, &[named("named", "Wall"), named("missing", "Stream")]);
    let end = Instant::now() + Duration::from_secs(5);
    while a.view().down.first().map(|(route, _)| route.clone()) != Some(named("missing", "Stream")) {
        assert!(Instant::now() < end, "{:?}", a.view().down);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(opened.load(Ordering::SeqCst), tried, "nothing opened for a name");
}

/// Test cards, by device: "gone" does not open while GONE, "bad" fails once (its third frame after BREAK).
static GONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static BREAK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static OPENED: Mutex<Vec<Vec<String>>> = Mutex::new(Vec::new());
struct Card(bool);
impl Output for Card {
    fn present(&mut self, _: &OffscreenGlContext, _: &Picture, _: u64) -> Result<(), OutputError> {
        if self.0 && BREAK.swap(false, Ordering::SeqCst) { Err(OutputError::Retry("the card stopped taking frames".into())) } else { Ok(()) }
    }
    fn frame_rate(&self) -> Option<FrameRate> {
        Some(FrameRate::per_second(40))
    }
}
fn cards(routes: &[Route]) -> Result<Vec<Box<dyn Output>>, OutputError> {
    let names: Vec<String> = routes.iter().filter_map(|r| r.decklink_device().map(|device| device.0.clone())).collect();
    OPENED.lock().push(names.clone());
    std::thread::sleep(Duration::from_millis(300)); // a card is slow to open
    if names.iter().any(|n| n == "bad") && GONE.load(Ordering::SeqCst) {
        return Err(OutputError::Retry("bad: no such device".into()));
    }
    Ok(names.iter().map(|n| Box::new(Card(n == "bad")) as Box<dyn Output>).collect())
}

/// Fill + key on two cards; the key fails and its card is gone for a while: the fill stays on air and the ME keeps
/// its pace while the key is tried again; once it opens, both restart together. A routing that changes in the
/// middle of a try is not disturbed by it.
#[test]
fn failed_cards_come_back_by_themselves() {
    let _gl = gl::TEST_LOCK.lock();
    let route = |sink: &str, feed| Route { shows: Shown::Me { me: "A".into(), feed, ftb: FadesWithFtb(true) }, ..Route::program(Sink::DeckLink(sink.into()), &"A".into()) };
    let routes = vec![route("good:1080p50:fill", Feed::Dsks), route("bad:1080p50:key", Feed::Dsks)];
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let config = MeConfig { width: PictureSide::new(32), height: PictureSide::new(18), ..Default::default() };
    capture_log();
    let settings = MeSettings { transition_rate: Default::default(), frame_rate: crate::clock::FrameRate::per_second(10), vsync: false, show: test_show().for_me(&"A".into()), clock: Default::default(), clock_role: crate::clock::ClockRole::Leader, reader: 0, presented_windows: Default::default() };
    let spec = MeSpec { name: "A".into(), config, routes: routes.clone() };
    let a = start(spec, gl.share_group(), settings, Arc::new(cards)).unwrap();
    let mes = vec![a.presenter()];
    let opened = || std::mem::take(&mut *OPENED.lock());
    let view = || a.view();
    let wait = |what: &str, ok: &dyn Fn() -> bool| {
        let t = Instant::now();
        while !ok() {
            assert!(t.elapsed() < Duration::from_secs(8), "{}: {:?} {:?}", what, view().down, log_lines());
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    assert_eq!(opened(), [["good", "bad"]]);
    GONE.store(true, Ordering::SeqCst);
    BREAK.store(true, Ordering::SeqCst);
    wait("the key fails", &|| view().down.len() == 1);
    assert!(matches!(view().retry_in, RetryIn::After(wait) if wait <= Duration::from_secs(3)), "the page shows when it is tried again");
    // by itself after 3 s: only the failed one, the fill stays on air
    wait("tried", &|| view().down[0].1 == "bad: no such device");
    assert_eq!(opened(), [["bad"]]);
    assert_eq!((view().down.len(), view().frame_rate), (1, FrameRate::per_second(40)));
    // its card is back; the operator does not want to wait
    GONE.store(false, Ordering::SeqCst);
    retry_outputs(&mes).unwrap();
    wait("back", &|| view().down.is_empty() && OPENED.lock().len() == 2);
    let o = opened();
    assert_eq!(o[0], ["bad"]);
    let mut both = o[1].clone();
    both.sort();
    assert_eq!(both, ["bad", "good"], "both restart together");
    // down again, and the routing drops it while it is being opened
    BREAK.store(true, Ordering::SeqCst);
    wait("fails again", &|| view().down.len() == 1);
    retry_outputs(&mes).unwrap();
    wait("trying", &|| !OPENED.lock().is_empty());
    apply_routes(&mes, &routes[..1]).unwrap();
    std::thread::sleep(Duration::from_millis(500));
    assert!(view().down.is_empty() && view().error.is_none());
    assert_eq!(opened(), [vec!["bad"], vec!["good"]]);
    drop(a);
}

/// A running ME takes a new routing: an output moves to another ME (closed there first), one is added. Two MEs
/// on one show clock (A drives it, B follows) and one show.
#[test]
fn reroute_moves_outputs_between_mes() {
    let _gl = gl::TEST_LOCK.lock();
    let show = test_show();
    let clock = Arc::new(Clock::default());
    let route = |name: &str, me: &str, feed| Route { shows: Shown::Me { me: me.into(), feed, ftb: FadesWithFtb(true) }, ..Route::program(Sink::Syphon(SyphonName(format!("reroute-{}", name))), &me.into()) };
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    capture_log();
    let config = MeConfig { width: PictureSide::new(32), height: PictureSide::new(18), ..Default::default() };
    let settings = |reader: usize| MeSettings { transition_rate: Default::default(), frame_rate: crate::clock::FrameRate::per_second(30), vsync: false, show: show.for_me(&"A".into()), clock: clock.clone(), clock_role: if reader == 0 { crate::clock::ClockRole::Leader } else { crate::clock::ClockRole::Follower }, reader, presented_windows: Default::default() };
    let spec = |name: &str, routes| MeSpec { name: name.into(), config: config.clone(), routes };
    let a = start(spec("A", vec![route("one", "A", Feed::Program)]), gl.share_group(), settings(0), Arc::new(recording_outputs)).unwrap();
    let b = start(spec("B", vec![]), gl.share_group(), settings(1), Arc::new(recording_outputs)).unwrap();
    std::thread::sleep(Duration::from_millis(400));
    assert!(recorded("reroute-one").len() > 0, "A writes one");
    let mes = vec![a.presenter(), b.presenter()];
    // an ME that does not exist: refused, nothing changes
    assert!(apply_routes(&mes, &[route("one", "C", Feed::Program)]).is_err());
    apply_routes(&mes, &[route("one", "B", Feed::Clean), route("two", "A", Feed::Dsks)]).unwrap();
    let log_text = log_lines();
    assert!(log_text.contains("A: output closed: Syphon"), "{}", log_text);
    assert!(log_text.contains("B: output: Syphon") && log_text.contains("B clean"), "{}", log_text);
    let n = recorded("reroute-one").len();
    std::thread::sleep(Duration::from_millis(400));
    assert!(recorded("reroute-two").len() > 0, "A writes two");
    assert!(recorded("reroute-one").len() > n, "B goes on writing one");
    // the test image on one output (its feed is empty), while it is asked for
    let last = |name: &str| {
        let f = recorded(&format!("reroute-{}", name));
        f[f.len() - 1].1.clone()
    };
    let empty = last("two");
    let ask = IdentifyRequest { route: route("two", "A", Feed::Dsks), lines: ["Syphon".into(), "two".into()], flash: false, grid: false };
    for presenter in &mes {
        presenter.commands.send(OutputsCmd::Identify(vec![ask.clone()])).unwrap();
    }
    std::thread::sleep(Duration::from_millis(500));
    // (the frame at its edge: white, opaque)
    let white = |rgba: &[u8]| rgba.windows(64).any(|w| w.iter().all(|b| *b == 255));
    assert!(white(&last("two")) && !white(&empty), "the test image");
    assert!(!white(&last("one")), "the other output shows its feed");
    std::thread::sleep(Duration::from_millis(2200));
    assert!(last("two") == empty, "nobody asks any more: its feed again");
    drop((a, b));
}

/// Each output its section of the ME's picture (here the grid), at its own size; a section dragged goes on without the output
/// being opened again, and one that is taken away shows all of it.
#[test]
fn outputs_show_their_sections() {
    let _gl = gl::TEST_LOCK.lock();
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let config = MeConfig { width: PictureSide::new(64), height: PictureSide::new(36), ..Default::default() };
    let settings = MeSettings { transition_rate: Default::default(), frame_rate: FrameRate::per_second(30), vsync: false, show: test_show().for_me(&"A".into()), clock: Default::default(), clock_role: crate::clock::ClockRole::Leader, reader: 0, presented_windows: Default::default() };
    let route = |name: &str, section: Option<Section>| Route { section, ..Route::program(Sink::Syphon(SyphonName(format!("section-{name}"))), &"A".into()) };
    let section = |centre, size, angle: f64| Section::new(centre, size, Angle::degrees(angle));
    let card = Route { section: section((32.0, 18.0), (64.0, 36.0), 180.0), ..Route::program(Sink::DeckLink("section-card:1080p50:fill".into()), &"A".into()) };
    let routes = vec![route("whole", None), route("right", section((48.0, 18.0), (32.0, 36.0), 0.0)), route("turned", section((32.0, 18.0), (36.0, 64.0), 90.0)), card];
    capture_log();
    let a = start(MeSpec { name: "A".into(), config, routes: routes.clone() }, gl.share_group(), settings, Arc::new(recording_outputs)).unwrap();
    let ask = |route: &Route| IdentifyRequest { route: route.clone(), lines: Default::default(), flash: false, grid: true };
    let show_grid = || a.presenter().commands.send(OutputsCmd::Identify(routes.iter().map(ask).collect())).unwrap();
    let last = |name: &str| recorded(name).last().unwrap().1.clone();
    show_grid();
    std::thread::sleep(Duration::from_millis(400));
    let whole = last("section-whole");
    let at = |x: usize, y: usize| whole[(y * 64 + x) * 4..][..4].to_vec();
    let right: Vec<u8> = (0..36).flat_map(|y| (32..64).flat_map(move |x| [(x, y)])).flat_map(|(x, y)| at(x, y)).collect();
    assert_eq!((whole.len(), last("section-right") == right), (64 * 36 * 4, true));
    // turned clockwise by a quarter: its bottom left is the picture's top left (rows from the bottom)
    let turned = last("section-turned");
    assert!((0..64).all(|y| (0..36).all(|x| turned[(y * 36 + x) * 4..][..4] == at(y, 35 - x)[..])), "turned");
    let around: Vec<u8> = (0..36).rev().flat_map(|y| (0..64).rev().map(move |x| (x, y))).flat_map(|(x, y)| at(x, y)).collect();
    assert!(last("section-card:1080p50:fill") == around, "upside down on the card");
    // dragged, half over the edge; taken away
    let moved = vec![route("whole", section((64.0, 18.0), (64.0, 36.0), 0.0)), route("right", None)];
    show_grid();
    apply_routes(&[a.presenter()], &moved).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let half = last("section-whole");
    assert!((0..36).all(|y| (0..32).all(|x| half[(y * 64 + x) * 4..][..4] == at(x + 32, y)[..]) && (32..64).all(|x| half[(y * 64 + x) * 4..][..4] == [0, 0, 0, 255])));
    assert!(last("section-right") == whole);
    assert_eq!(log_lines().matches("A: output: Syphon \"section-whole").count(), 0, "it stayed open");
    // the program itself, cut: black, and nothing failed
    std::thread::sleep(Duration::from_millis(2000));
    assert!(last("section-whole").chunks(4).all(|pixel| pixel[..3] == [0, 0, 0]));
    assert!(a.view().warnings.is_empty() && !log_lines().contains("A: sections"));
}
