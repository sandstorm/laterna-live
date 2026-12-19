//! An ME's outputs: those its routes name (DeckLink, Syphon, PNG), each with its feed, and the output window. One that
//! fails is closed (on a thread of its own: a card may take seconds) and listed as down; the others and the ME go on,
//! at the same frame rate, paced by the system clock when the card that failed was the one that clocked them. Down
//! outputs are opened again by themselves every few seconds (`reopen`), DeckLink cards on a thread; an ME's cards
//! start together (fill and key on the same frame). A new routing comes in two steps over all MEs (`apply_routes`).

use std::sync::atomic::{AtomicU64, Ordering};
use crate::clock::Rate;
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;

use parking_lot::Mutex;
use std::time::{Duration, Instant};

use laterna_base_gl::{OffscreenGlContext, WindowSurface};
use laterna_core::ports::{OpenRefreshes, Output, OutputError, OutputFactory};
use laterna_core::show::route::{describe, Route, Sink};

use crate::render::identify::Identify;
use crate::me::reopen::{Cards, Reopen};
use super::feeds::feed_key;
use super::handle::Cmd;
use super::me::Me;

/// The two steps of a new routing, each sent to every ME and waited for: first every ME closes the outputs it
/// no longer has (so a device can move to another ME), then every ME opens the ones it lacks.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum RoutePhase {
    Close,
    Open,
    /// no new routing: the failed outputs are tried again now, not after the wait
    Retry,
}

/// Applies a routing to running MEs: (name, command sender) per ME. Errors of single outputs are collected;
/// the MEs keep running with what opened.
pub fn apply_routes(mes: &[(String, Sender<Cmd>)], routes: &[Route]) -> Result<(), String> {
    laterna_core::show::route::check(routes, &mes.iter().map(|b| b.0.clone()).collect::<Vec<_>>())?;
    // (one that is switched off is closed as one that is gone)
    let on: Vec<Route> = routes.iter().filter(|r| r.on).cloned().collect();
    send_routes(mes, &on, &[RoutePhase::Close, RoutePhase::Open])
}

/// Every ME tries its failed outputs again now (it does so by itself every few seconds); returns at once.
pub fn retry_outputs(mes: &[(String, Sender<Cmd>)]) -> Result<(), String> {
    send_routes(mes, &[], &[RoutePhase::Retry])
}

fn send_routes(mes: &[(String, Sender<Cmd>)], routes: &[Route], phases: &[RoutePhase]) -> Result<(), String> {
    let mut errors = vec![];
    for &phase in phases {
        let acks: Vec<_> = mes
            .iter()
            .map(|(_, tx)| {
                let (atx, arx) = channel();
                let _ = tx.send(Cmd::Route(routes.to_vec(), phase, atx));
                arx
            })
            .collect();
        for (a, (name, _)) in acks.into_iter().zip(mes) {
            match a.recv_timeout(Duration::from_secs(10)) {
                Ok(Ok(())) => {}
                Ok(Err(e)) => errors.push(e),
                Err(_) => errors.push(format!("ME {}: no answer", name)),
            }
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

/// An ME's output window (HDMI): made on the thread that owns the windows, presented by the ME thread, so the
/// program reaches the display at the ME's pace whatever that thread does.
pub struct OutSurface {
    pub surface: WindowSurface,
    /// the window's size in pixels (w << 32 | h), kept current by the windows' thread
    size: AtomicU64,
    /// its display's refresh rate in mHz (0: unknown), kept current by the windows' thread
    refresh_mhz: AtomicU64,
    /// its display's system id (0: unknown)
    display: std::sync::atomic::AtomicU32,
    /// how to wait for its display's refreshes, where that is possible
    open_refreshes: Option<OpenRefreshes>,
    /// what is wrong with its display's mode, as the windows' thread sees it
    advice: Mutex<Option<String>>,
}

impl OutSurface {
    pub fn new(surface: WindowSurface, open_refreshes: Option<OpenRefreshes>) -> OutSurface {
        OutSurface {
            surface,
            size: AtomicU64::new(0),
            refresh_mhz: AtomicU64::new(0),
            display: Default::default(),
            open_refreshes,
            advice: Mutex::new(None),
        }
    }
    pub fn set_display(&self, id: u32) {
        self.display.store(id, Ordering::Relaxed);
    }
    /// Its display and how to wait for that one's refreshes, if both are known.
    pub(super) fn refreshes(&self) -> Option<(u32, OpenRefreshes)> {
        let id = self.display.load(Ordering::Relaxed);
        self.open_refreshes.filter(|_| id != 0).map(|o| (id, o))
    }
    /// Notes what is wrong with the display; whether that is new.
    pub fn set_advice(&self, a: Option<String>) -> bool {
        let mut now = self.advice.lock();
        let new = *now != a;
        *now = a;
        new
    }
    pub fn advice(&self) -> Option<String> {
        self.advice.lock().clone()
    }
    pub fn set_refresh(&self, mhz: u32) {
        self.refresh_mhz.store(mhz as u64, Ordering::Relaxed);
    }
    /// The display's refresh rate (0: unknown).
    pub fn hz(&self) -> f64 {
        self.refresh_mhz.load(Ordering::Relaxed) as f64 / 1000.0
    }
    /// Swaps at every n-th refresh, so a 120 Hz display shows a 60 fps ME without rendering twice as often.
    pub(super) fn interval(&self, rate: Rate) -> i32 {
        let hz = self.hz();
        if hz <= 0.0 {
            return 1;
        }
        ((hz / rate.fps()).round() as i32).max(1)
    }
    pub fn set_size(&self, w: u32, h: u32) {
        self.size.store((w as u64) << 32 | h as u64, Ordering::Relaxed);
    }
    pub(super) fn size(&self) -> (i32, i32) {
        let v = self.size.load(Ordering::Relaxed);
        ((v >> 32) as i32, (v & 0xffff_ffff) as i32)
    }
}

/// A DeckLink output: an ME's cards open and start together.
fn is_card(r: &Route) -> bool {
    matches!(r.sink, Sink::DeckLink(_))
}

/// The outputs of an ME.
pub struct MeOutputs {
    /// the outputs (not the window) with their routes
    list: Vec<(Route, Box<dyn Output>)>,
    make: Arc<dyn OutputFactory>,
    /// outputs that failed (while running or to open) and why; still routed here. A routing that keeps them does not
    /// reopen them, `retry_step` does (unless their error gives up)
    pub down: Vec<(Route, OutputError)>,
    pub reopen: Reopen,
    /// the outputs that show the test image
    pub identify: Identify,
    /// the output window while it is shown
    pub window: Option<Arc<OutSurface>>,
    /// the output window failed: why, and when it is tried again
    pub window_down: Option<(String, Instant)>,
}

impl MeOutputs {
    /// Opens the outputs of `routes` (not the window): the DeckLink ones together, each other one alone. One that does
    /// not open (a card another program uses, not plugged in) is down, as if it had failed on air: the show starts
    /// without it, `retry_step` tries it again.
    pub fn open(me: &str, routes: &[Route], make: Arc<dyn OutputFactory>) -> MeOutputs {
        let sinks: Vec<Route> = routes.iter().filter(|r| r.sink != Sink::Window && r.on).cloned().collect();
        let (cards, others): (Vec<Route>, Vec<Route>) = sinks.into_iter().partition(is_card);
        let (mut list, mut down): (Vec<(Route, Box<dyn Output>)>, Vec<(Route, OutputError)>) = (vec![], vec![]);
        for rs in std::iter::once(cards).chain(others.into_iter().map(|r| vec![r])).filter(|rs| !rs.is_empty()) {
            match make.open(&rs) {
                Ok(opened) => list.extend(rs.into_iter().zip(opened)),
                Err(e) => down.extend(rs.into_iter().map(|r| (r, e.clone()))),
            }
        }
        for (r, e) in &down {
            log::warn!("{}: OUTPUT DOWN: {}: {} ({})", me, describe(r), e, if e.retried() { "the show starts without it; tried again every few seconds" } else { "the show starts without it" });
        }
        MeOutputs { list, make, down, reopen: Reopen::default(), identify: Default::default(), window: None, window_down: None }
    }

    /// The frame sizes the outputs need (a DeckLink mode).
    pub fn sizes(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        self.list.iter().filter_map(|(_, o)| o.size())
    }

    /// The frame rate of an output with its own clock (DeckLink), if one is open.
    pub fn frame_rate(&self) -> Option<Rate> {
        self.list.iter().find_map(|(_, o)| o.frame_rate())
    }

    /// The routes of the open outputs.
    pub fn routes(&self) -> impl Iterator<Item = &Route> {
        self.list.iter().map(|(r, _)| r)
    }

    pub fn set_window(&mut self, w: Option<Arc<OutSurface>>) {
        self.window = w;
        self.window_down = None;
    }

    /// What is wrong with the outputs (`MeView::warnings`).
    pub fn warnings(&self) -> Vec<String> {
        let mut v: Vec<String> = self.down.iter().map(|(r, e)| format!("OUTPUT DOWN: {}: {}", describe(r), e)).collect();
        v.extend(self.window_down.iter().map(|(e, _)| format!("OUTPUT DOWN: window: {} (tried again every second)", e)));
        v.extend(self.window.as_ref().and_then(|w| w.advice()).map(|a| format!("output display: {}", a)));
        v
    }

    /// The end, while the context is current.
    pub fn close(&mut self, gl: &OffscreenGlContext) {
        for (_, o) in self.list.iter_mut() {
            o.close(gl);
        }
        self.reopen.settle();
        laterna_core::ports::join_retired();
        self.identify.clear(&gl.gl);
    }
}

impl Me {
    /// One step of a new routing (apply_routes). An output stays open when its route's sink is still this ME's;
    /// only its feed and FTB change then. DeckLink outputs open together (one playback group), so when this
    /// ME's set of DeckLink outputs changes, all of them reopen.
    pub(super) fn reroute(&mut self, all: &[Route], phase: RoutePhase) -> Result<(), String> {
        let mine: Vec<&Route> = all.iter().filter(|r| r.me == self.name).collect();
        let decklinks = |rs: &mut dyn Iterator<Item = &Route>| -> Vec<String> {
            let mut v: Vec<String> = rs.filter_map(|r| if let Sink::DeckLink(d) = &r.sink { Some(d.clone()) } else { None }).collect();
            v.sort();
            v
        };
        let o = &mut self.outputs;
        // a failed output counts as one it has: a routing that changes something else (a trim, sent while dragging)
        // must not reopen the cards on air
        let dl_changed = decklinks(&mut mine.iter().copied()) != decklinks(&mut o.list.iter().map(|(r, _)| r).chain(o.down.iter().map(|(r, _)| r)));
        let stays = |r: &Route| mine.iter().any(|m| m.sink == r.sink) && !(dl_changed && is_card(r));
        match phase {
            RoutePhase::Retry => {
                o.reopen.now();
                Ok(())
            }
            RoutePhase::Close => {
                if dl_changed {
                    // a card being opened for the old routing: let go of it first
                    o.reopen.settle();
                }
                let (keep, gone): (Vec<_>, Vec<_>) = std::mem::take(&mut o.list).into_iter().partition(|(r, _)| stays(r));
                o.list = keep;
                o.down.retain(|(r, _)| stays(r));
                for (r, mut out) in gone {
                    out.close(&self.gl);
                    drop(out);
                    log::info!("{}: output closed: {}", self.name, describe(&r));
                }
                Ok(())
            }
            RoutePhase::Open => {
                // the kept ones: their feed now
                for r in o.list.iter_mut().map(|(r, _)| r).chain(o.down.iter_mut().map(|(r, _)| r)) {
                    if let Some(m) = mine.iter().find(|m| m.sink == r.sink) {
                        *r = (*m).clone();
                    }
                }
                let new: Vec<Route> = mine.iter().filter(|m| m.sink != Sink::Window && !o.list.iter().any(|(r, _)| r.sink == m.sink) && !o.down.iter().any(|(r, _)| r.sink == m.sink)).map(|m| (*m).clone()).collect();
                // the DeckLink ones together, each other one alone: one that does not open keeps no other from opening
                let (cards, others): (Vec<Route>, Vec<Route>) = new.into_iter().partition(is_card);
                let mut errors = vec![];
                for new in std::iter::once(cards).chain(others.into_iter().map(|r| vec![r])).filter(|n| !n.is_empty()) {
                    match self.outputs.make.open(&new) {
                        Ok(opened) => {
                            for (r, out) in new.into_iter().zip(opened) {
                                if let Err(e) = self.add_output(r.clone(), out) {
                                    errors.push(format!("{}: {}", describe(&r), e));
                                    self.outputs.down.push((r, e));
                                }
                            }
                        }
                        Err(e) => {
                            self.outputs.down.extend(new.into_iter().map(|r| (r, e.clone())));
                            errors.push(e.to_string());
                        }
                    }
                }
                let res = if errors.is_empty() { Ok(()) } else { Err(errors.join("; ")) };
                self.feeds.route_window(&mine.iter().map(|r| (*r).clone()).collect::<Vec<_>>());
                self.follow_outputs();
                // feeds nobody takes any more
                let window = self.outputs.window.is_some();
                self.feeds.drop_unused(&self.gl.gl, self.outputs.routes(), window);
                if let Err(e) = &res {
                    log::warn!("{}: routing: {}", self.name, e);
                }
                res
            }
        }
    }

    /// An output that was opened goes on air (if it has the ME's frame size).
    fn add_output(&mut self, r: Route, mut o: Box<dyn Output>) -> Result<(), OutputError> {
        if let Some((w, h)) = o.size().filter(|s| *s != (self.width, self.height)) {
            o.close(&self.gl);
            return Err(OutputError::GiveUp(format!("{}x{}, but ME {} is {}x{}", w, h, self.name, self.width, self.height)));
        }
        log::info!("{}: output: {} ← {} {}{}", self.name, describe(&r), self.name, r.feed.name(), if r.ftb { "" } else { " (no FTB)" });
        self.outputs.list.push((r, o));
        Ok(())
    }

    /// The ME's frame rate and pace from the outputs it has now (a failed card: its frame rate stays).
    fn follow_outputs(&mut self) {
        let kept_card = self.outputs.down.iter().any(|(r, _)| is_card(r));
        self.pacing.follow(self.outputs.frame_rate(), kept_card);
    }

    /// Tries the failed outputs again every few seconds. DeckLink cards open on a thread. An ME's cards start
    /// together (fill and key on the same frame), so when one comes back the others restart with it; they stay on
    /// air until it is known that the failed one opens.
    pub(super) fn retry_step(&mut self) {
        if let Some(a) = self.outputs.reopen.finished() {
            match a.opened {
                Ok(mut cards) if a.probe => {
                    let (others, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut self.outputs.list).into_iter().partition(|(r, _)| is_card(r));
                    self.outputs.list = keep;
                    for (r, mut o) in others {
                        o.close(&self.gl);
                        cards.0.push(o);
                        log::info!("{}: {} restarts together with the output that comes back", self.name, describe(&r));
                        self.outputs.down.push((r, OutputError::Retry("restarts together with the ME's other DeckLink outputs".into())));
                    }
                    self.follow_outputs();
                    let all = self.outputs.down.iter().map(|(r, _)| r).filter(|r| is_card(r)).cloned().collect();
                    self.outputs.reopen.start(self.outputs.make.clone(), all, false, cards);
                }
                Ok(cards) => self.back(a.routes, cards.0),
                Err(e) => self.still_down(&a.routes, e),
            }
        }
        if !self.outputs.down.iter().any(|(_, e)| e.retried()) {
            return self.outputs.reopen.idle();
        }
        self.outputs.reopen.down();
        if !self.outputs.reopen.due() {
            return;
        }
        let (cards, others): (Vec<Route>, Vec<Route>) = self.outputs.down.iter().filter(|(_, e)| e.retried()).map(|(r, _)| r.clone()).partition(is_card);
        for r in others {
            let r = vec![r];
            match self.outputs.make.open(&r) {
                Ok(o) => self.back(r, o),
                Err(e) => self.still_down(&r, e),
            }
        }
        self.outputs.reopen.again();
        if !cards.is_empty() {
            let probe = self.outputs.list.iter().any(|(r, _)| is_card(r));
            self.outputs.reopen.start(self.outputs.make.clone(), cards, probe, Cards(vec![]));
        }
    }

    /// Failed outputs that were opened again.
    fn back(&mut self, routes: Vec<Route>, opened: Vec<Box<dyn Output>>) {
        for (r, o) in routes.into_iter().zip(opened) {
            // the route as it is now (its feed or trim may have changed meanwhile)
            let Some(i) = self.outputs.down.iter().position(|(d, _)| d.sink == r.sink) else { continue };
            let (r, _) = self.outputs.down.remove(i);
            match self.add_output(r.clone(), o) {
                Ok(()) => self.outputs.reopen.opened(),
                Err(e) => self.outputs.down.push((r, e)),
            }
        }
        self.follow_outputs();
        self.outputs.reopen.again();
    }

    fn still_down(&mut self, routes: &[Route], e: OutputError) {
        let mut said = vec![];
        for (r, why) in self.outputs.down.iter_mut().filter(|(d, _)| routes.iter().any(|r| r.sink == d.sink)) {
            if *why != e {
                said.push(format!("still down: {}: {}", describe(r), e));
                *why = e.clone();
            }
        }
        for s in said {
            log::warn!("{}: {}", self.name, s);
        }
        self.outputs.reopen.again();
    }

    /// Each output its feed (or the test image).
    pub(super) fn present_outputs(&mut self) {
        let o = &mut self.outputs;
        o.identify.draw(&self.gl.gl, (self.width, self.height), self.pacing.tick().seconds(), self.pacing.target_fps(), self.gl.fbo);
        let fbos: Vec<_> = o.list.iter().map(|(r, _)| o.identify.of(&r.sink).unwrap_or_else(|| self.feeds.fbo(feed_key(r), self.gl.fbo))).collect();
        let mut failed = vec![];
        for (i, ((_, out), fbo)) in o.list.iter_mut().zip(fbos).enumerate() {
            if let Err(e) = out.present(&self.gl, fbo, self.frame) {
                failed.push((i, e));
            }
        }
        for (i, e) in failed.into_iter().rev() {
            let (r, mut out) = self.outputs.list.remove(i);
            out.close(&self.gl);
            out.retire();
            log::warn!("{}: OUTPUT DOWN: {}: {} (the ME goes on)", self.name, describe(&r), e);
            if matches!(e, OutputError::Reopen(_)) {
                self.outputs.reopen.now();
            } else {
                self.outputs.reopen.failed();
            }
            self.outputs.down.push((r, e));
            self.pacing.set_clocked(self.outputs.frame_rate().is_some());
        }
    }

    /// The output window (HDMI): with vsync (unless DeckLink clocks the ME) the swap paces the ME.
    /// A window that fails is tried again every second.
    pub(super) fn present_window(&mut self) {
        let fbo = self.outputs.identify.of(&Sink::Window).unwrap_or_else(|| self.feeds.fbo(self.feeds.window, self.gl.fbo));
        let Some(win) = self.outputs.window.clone() else { return };
        let (ww, wh) = win.size();
        if ww == 0 || wh == 0 || self.outputs.window_down.as_ref().is_some_and(|(_, again)| Instant::now() < *again) {
            return;
        }
        match self.pacing.swap(&self.gl, &win, fbo, (self.width, self.height)) {
            Ok(()) => {
                if self.outputs.window_down.take().is_some() {
                    log::info!("{}: output window: back", self.name);
                }
            }
            Err(e) => {
                // the rest of the frame needs the context, not the window
                self.gl.make_current_surfaceless();
                if self.outputs.window_down.is_none() {
                    log::warn!("{}: OUTPUT DOWN: window: {} (the ME goes on)", self.name, e);
                }
                self.outputs.window_down = Some((e, Instant::now() + Duration::from_secs(1)));
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::tests::test_show;
    use super::super::handle::{start, MeSettings};
    use laterna_core::show::config::{MeConfig, MeSpec};
    use super::*;
    use crate::clock::Clock;
    use laterna_core::testing::{capture_log, log_lines};
    use crate::testing::{recorded, recording_outputs};
    use laterna_base_gl::{self as gl, GLuint};
    use laterna_core::api::command::IdentifyAsk;
    use laterna_core::show::route::Feed;

    /// Recording outputs, and as Syphon outputs: "missing" does not open, "fails" and "panics" are `Failing`.
    fn outputs(routes: &[Route]) -> Result<Vec<Box<dyn Output>>, OutputError> {
        routes
            .iter()
            .map(|r| match &r.sink {
                Sink::Syphon(n) if n == "missing" => Err(OutputError::Retry("no such output".into())),
                Sink::Syphon(n) => Ok(Box::new(Failing(n == "panics")) as Box<dyn Output>),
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
        fn frame_rate(&self) -> Option<Rate> {
            Some(Rate::per_second(40))
        }
    }

    /// An output that fails is closed and reported; the ME goes on with the others at the failed one's frame rate, and
    /// a routing that only changes a trim does not touch it. A crash in the ME's own frame costs that frame.
    #[test]
    fn an_me_survives_failing_outputs() {
        let _gl = gl::TEST_LOCK.lock();
        let frames: Vec<u64> = (1..100_000).collect();
        let route = |sink| Route { sink, me: "A".into(), feed: Feed::Program, ftb: true, trim: 1.0, on: true };
        let gl = OffscreenGlContext::new(16, 16).unwrap();
        for name in ["fails", "panics"] {
            let dir = format!("failing-{}", name);
            let routes = vec![route(Sink::Syphon(name.into())), route(Sink::Png(dir.clone(), frames.clone()))];
            let config = MeConfig { width: Some(32), height: Some(18), ..Default::default() };
            let settings = MeSettings { rate: 1.0, automix: false, fps: crate::clock::Rate::per_second(10), vsync: false, show: test_show().for_me(), clock: Default::default(), master: true, reader: 0 };
            let spec = MeSpec { name: "A".into(), config, routes: routes.clone(), window: None };
            let a = start(spec, gl.share_group(), settings, Arc::new(outputs)).unwrap();
            std::thread::sleep(Duration::from_millis(1000));
            let v = a.view();
            assert_eq!(v.error, None, "{}: it goes on", name);
            assert_eq!(v.target_fps, Rate::per_second(40), "{}: at the same frame rate", name);
            assert_eq!(v.warnings.len(), 1, "{}: {:?}", name, v.warnings);
            assert!(has(&dir, 9), "{}: the other output goes on", name);
            if name == "panics" {
                assert!(v.down.is_empty());
                assert!(v.warnings[0].contains("test output"), "{:?}", v.warnings);
                continue;
            }
            assert_eq!(v.down, [(routes[0].clone(), "cable out".to_string())]);
            assert!(has(&dir, 5), "the others get the frame that failed");
            let mes = vec![("A".to_string(), a.sender())];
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
            let unopened = vec![routes[0].clone(), route(Sink::Syphon("missing".into())), route(Sink::Png(more.clone(), frames.clone()))];
            assert!(apply_routes(&mes, &unopened).unwrap_err().contains("no such output"));
            std::thread::sleep(Duration::from_millis(200));
            assert_eq!(a.view().down, [(unopened[1].clone(), "no such output".to_string())]);
            assert!(!recorded(&more).is_empty());
            apply_routes(&mes, &routes[1..]).unwrap();
            std::thread::sleep(Duration::from_millis(100));
            assert!(a.view().warnings.is_empty(), "no longer routed: no longer missed");
        }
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
        fn frame_rate(&self) -> Option<Rate> {
            Some(Rate::per_second(40))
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
        let route = |sink: &str, feed| Route { sink: Sink::DeckLink(sink.into()), me: "A".into(), feed, ftb: true, trim: 1.0, on: true };
        let routes = vec![route("good:1080p50:fill", Feed::Keys), route("bad:1080p50:key", Feed::Keys)];
        let gl = OffscreenGlContext::new(16, 16).unwrap();
        let config = MeConfig { width: Some(32), height: Some(18), ..Default::default() };
        capture_log();
        let settings = MeSettings { rate: 1.0, automix: false, fps: crate::clock::Rate::per_second(10), vsync: false, show: test_show().for_me(), clock: Default::default(), master: true, reader: 0 };
        let spec = MeSpec { name: "A".into(), config, routes: routes.clone(), window: None };
        let a = start(spec, gl.share_group(), settings, Arc::new(cards)).unwrap();
        let mes = vec![("A".to_string(), a.sender())];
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
        assert!((1..=3).contains(&view().retry_in), "the page shows when it is tried again");
        // by itself after 3 s: only the failed one, the fill stays on air
        wait("tried", &|| view().down[0].1 == "bad: no such device");
        assert_eq!(opened(), [["bad"]]);
        assert_eq!((view().down.len(), view().target_fps), (1, Rate::per_second(40)));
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
        let frames: Vec<u64> = (1..100_000).collect();
        let png = |name: &str, me: &str, feed| Route { sink: Sink::Png(format!("reroute-{}", name), frames.clone()), me: me.into(), feed, ftb: true, trim: 1.0, on: true };
        let gl = OffscreenGlContext::new(16, 16).unwrap();
        capture_log();
        let config = MeConfig { width: Some(32), height: Some(18), ..Default::default() };
        let settings = |reader: usize| MeSettings { rate: 1.0, automix: false, fps: crate::clock::Rate::per_second(30), vsync: false, show: show.for_me(), clock: clock.clone(), master: reader == 0, reader };
        let spec = |name: &str, routes| MeSpec { name: name.into(), config: config.clone(), routes, window: None };
        let a = start(spec("A", vec![png("one", "A", Feed::Program)]), gl.share_group(), settings(0), Arc::new(recording_outputs)).unwrap();
        let b = start(spec("B", vec![]), gl.share_group(), settings(1), Arc::new(recording_outputs)).unwrap();
        std::thread::sleep(Duration::from_millis(400));
        assert!(recorded("reroute-one").len() > 0, "A writes one");
        let mes = vec![("A".to_string(), a.sender()), ("B".to_string(), b.sender())];
        // an ME that does not exist: refused, nothing changes
        assert!(apply_routes(&mes, &[png("one", "C", Feed::Program)]).is_err());
        apply_routes(&mes, &[png("one", "B", Feed::Clean), png("two", "A", Feed::Keys)]).unwrap();
        let log_text = log_lines();
        assert!(log_text.contains("A: output closed: PNG"), "{}", log_text);
        assert!(log_text.contains("B: output: PNG") && log_text.contains("B clean"), "{}", log_text);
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
        let ask = IdentifyAsk { route: png("two", "A", Feed::Keys), lines: ["PNG".into(), "two".into()], flash: false };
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
}
