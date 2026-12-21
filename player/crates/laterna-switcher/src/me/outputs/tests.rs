//! The outputs' tests: failing outputs, cards back by themselves, a routing that moves outputs between MEs.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use laterna_base_gl::{self as gl, GLuint, OffscreenGlContext};
use laterna_core::api::command::IdentifyRequest;
use laterna_core::api::me_view::RetryIn;
use laterna_core::ports::{Output, OutputError};
use laterna_core::show::config::{MeConfig, MeName, MeSpec};
use laterna_core::show::route::{Feed, OutputName, Route, Sink};
use laterna_core::testing::{capture_log, log_lines};
use parking_lot::Mutex;

use crate::clock::{Clock, FrameRate};
use crate::me::handle::{Cmd, MeSettings, start};
use crate::me::tests::test_show;
use crate::testing::{recorded, recording_outputs};
use super::routing::{apply_routes, retry_outputs};

/// Recording outputs, except these Syphon names: "missing" does not open, "fails" and "panics" are `Failing`.
fn outputs(routes: &[Route]) -> Result<Vec<Box<dyn Output>>, OutputError> {
    routes
        .iter()
        .map(|r| match &r.sink {
            Sink::Syphon(n) if n == "missing" => Err(OutputError::Retry("no such output".into())),
            Sink::Syphon(n) if n == "fails" || n == "panics" => Ok(Box::new(Failing(n == "panics")) as Box<dyn Output>),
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
    fn present(&mut self, _: &OffscreenGlContext, _: GLuint, index: u64) -> Result<(), OutputError> {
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
    let route = |sink| Route { sink, name: None, me: "A".into(), feed: Feed::Program, ftb: true, trim: 1.0, open: true };
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    for name in ["fails", "panics"] {
        let dir = format!("failing-{}", name);
        let routes = vec![route(Sink::Syphon(name.into())), route(Sink::Syphon(dir.clone()))];
        let config = MeConfig { width: Some(32), height: Some(18), ..Default::default() };
        let settings = MeSettings { transition_rate: Default::default(), automix: None, frame_rate: crate::clock::FrameRate::per_second(10), vsync: false, show: test_show().for_me(), clock: Default::default(), clock_role: crate::clock::ClockRole::Leader, reader: 0 };
        let spec = MeSpec { name: "A".into(), config, routes: routes.clone(), window: None };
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
        let mes = vec![(MeName::from("A"), a.sender())];
        let trimmed = vec![Route { trim: 0.5, ..routes[0].clone() }, routes[1].clone()];
        apply_routes(&mes, &trimmed).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(a.view().down[0].0, trimmed[0], "still down, with its new trim");
        // opened again: it works (its bad frames are over); the other output is not touched
        retry_outputs(&mes).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        assert!(a.view().warnings.is_empty(), "back");
        // one that does not open is down too, and keeps no other from opening
        let more = format!("{}-more", dir);
        let unopened = vec![routes[0].clone(), route(Sink::Syphon("missing".into())), route(Sink::Syphon(more.clone()))];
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
    let route = |sink: &str| Route { sink: Sink::Syphon(sink.into()), name: None, me: "A".into(), feed: Feed::Program, ftb: true, trim: 1.0, open: true };
    let config = MeConfig { width: Some(32), height: Some(18), ..Default::default() };
    let settings = MeSettings { transition_rate: Default::default(), automix: None, frame_rate: FrameRate::per_second(30), vsync: false, show: test_show().for_me(), clock: Default::default(), clock_role: crate::clock::ClockRole::Leader, reader: 0 };
    let a = start(MeSpec { name: "A".into(), config, routes: vec![route("named")], window: None }, gl.share_group(), settings, Arc::new(make)).unwrap();
    let named = |sink: &str, name: &str| route(sink).with_name(OutputName::new(name));
    let mes = vec![(MeName::from("A"), a.sender())];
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
    fn present(&mut self, _: &OffscreenGlContext, _: GLuint, _: u64) -> Result<(), OutputError> {
        if self.0 && BREAK.swap(false, Ordering::SeqCst) { Err(OutputError::Retry("the card stopped taking frames".into())) } else { Ok(()) }
    }
    fn frame_rate(&self) -> Option<FrameRate> {
        Some(FrameRate::per_second(40))
    }
}
fn cards(routes: &[Route]) -> Result<Vec<Box<dyn Output>>, OutputError> {
    let names: Vec<String> = routes.iter().filter_map(|r| r.decklink_device().map(String::from)).collect();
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
    let route = |sink: &str, feed| Route { sink: Sink::DeckLink(sink.into()), name: None, me: "A".into(), feed, ftb: true, trim: 1.0, open: true };
    let routes = vec![route("good:1080p50:fill", Feed::Dsks), route("bad:1080p50:key", Feed::Dsks)];
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    let config = MeConfig { width: Some(32), height: Some(18), ..Default::default() };
    capture_log();
    let settings = MeSettings { transition_rate: Default::default(), automix: None, frame_rate: crate::clock::FrameRate::per_second(10), vsync: false, show: test_show().for_me(), clock: Default::default(), clock_role: crate::clock::ClockRole::Leader, reader: 0 };
    let spec = MeSpec { name: "A".into(), config, routes: routes.clone(), window: None };
    let a = start(spec, gl.share_group(), settings, Arc::new(cards)).unwrap();
    let mes = vec![(MeName::from("A"), a.sender())];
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
    let route = |name: &str, me: &str, feed| Route { sink: Sink::Syphon(format!("reroute-{}", name)), name: None, me: me.into(), feed, ftb: true, trim: 1.0, open: true };
    let gl = OffscreenGlContext::new(16, 16).unwrap();
    capture_log();
    let config = MeConfig { width: Some(32), height: Some(18), ..Default::default() };
    let settings = |reader: usize| MeSettings { transition_rate: Default::default(), automix: None, frame_rate: crate::clock::FrameRate::per_second(30), vsync: false, show: show.for_me(), clock: clock.clone(), clock_role: if reader == 0 { crate::clock::ClockRole::Leader } else { crate::clock::ClockRole::Follower }, reader };
    let spec = |name: &str, routes| MeSpec { name: name.into(), config: config.clone(), routes, window: None };
    let a = start(spec("A", vec![route("one", "A", Feed::Program)]), gl.share_group(), settings(0), Arc::new(recording_outputs)).unwrap();
    let b = start(spec("B", vec![]), gl.share_group(), settings(1), Arc::new(recording_outputs)).unwrap();
    std::thread::sleep(Duration::from_millis(400));
    assert!(recorded("reroute-one").len() > 0, "A writes one");
    let mes = vec![(MeName::from("A"), a.sender()), (MeName::from("B"), b.sender())];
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
    let ask = IdentifyRequest { route: route("two", "A", Feed::Dsks), lines: ["Syphon".into(), "two".into()], flash: false };
    for (_, tx) in &mes {
        tx.send(Cmd::Identify(vec![ask.clone()])).unwrap();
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
