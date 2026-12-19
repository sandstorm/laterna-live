//! When an ME renders its next frame. The master ME advances the show clock at the start of each frame, a follower
//! waits for the clock's next tick. The master's frames are paced by a DeckLink card's clock (its present blocks),
//! by the output window's display (its swap waits for the refresh, or the display link does), or by the system clock
//! at the frame rate. Where the display's refreshes are known, those that came without a new picture are the frames
//! missed.

use std::sync::Arc;
use crate::clock::Rate;
use std::time::{Duration, Instant};

use laterna_algo_frametime::SwapDelay;

use laterna_core::ports::DisplayRefreshes;
use laterna_base_gl::{self as gl, GLuint, OffscreenGlContext};

use crate::clock::{Clock, FrameTime, Tick};
use super::outputs::OutSurface;

pub struct Pacing {
    clock: Arc<Clock>,
    /// this ME advances the show clock (else it waits for its ticks)
    master: bool,
    /// the show clock's tick of this frame
    tick: Tick,
    /// frames a second, measured
    fps: f64,
    /// the frame rate it aims at: an output's clock, else `fps_default`
    fps_cfg: Rate,
    /// the show's (or the ME's own) frame rate
    fps_default: Rate,
    /// an output (DeckLink) clocks the ME
    clocked: bool,
    /// the output window's swaps wait for the display
    vsync: bool,
    /// how long the last swap of the output window took (long: it waited for the display)
    swap_took: Duration,
    /// the last frame waited for the display's refresh itself, not in the swap
    linked: bool,
    /// refreshes of the display that came without a new picture, since the last frame
    refreshes_missed: u32,
    swap_delay: SwapDelay,
    /// the longest a swap itself took in this second
    swap_worst: Duration,
    /// the refreshes of the output window's display (its id), while they come
    link: Option<(u32, Box<dyn DisplayRefreshes>)>,
    /// no refreshes came: the link is tried again then
    link_again: Option<Instant>,
    /// when the last frame began
    last: Instant,
    /// paced by the system clock: since when, and the frames since then (the next is due at their end)
    paced: (Instant, FrameTime),
}

impl Pacing {
    pub fn new(clock: Arc<Clock>, master: bool, fps_default: Rate, output_rate: Option<Rate>, vsync: bool) -> Pacing {
        Pacing {
            clock,
            master,
            tick: Tick::default(),
            fps: 0.0,
            fps_cfg: output_rate.unwrap_or(fps_default),
            fps_default,
            clocked: output_rate.is_some(),
            vsync,
            swap_took: Duration::ZERO,
            linked: false,
            refreshes_missed: 0,
            swap_delay: SwapDelay::default(),
            swap_worst: Duration::ZERO,
            link: None,
            link_again: None,
            last: Instant::now(),
            paced: (Instant::now(), FrameTime::new(0, fps_default)),
        }
    }

    /// The show clock's tick of this frame.
    pub fn tick(&self) -> Tick {
        self.tick
    }

    /// Frames a second, as measured last.
    pub fn fps(&self) -> f64 {
        self.fps
    }

    /// The frame rate it aims at: an output's clock, else the show's.
    pub fn target_fps(&self) -> Rate {
        self.fps_cfg
    }

    /// An output (DeckLink) clocks the ME.
    pub fn clocked(&self) -> bool {
        self.clocked
    }

    /// The longest a swap itself took in this second.
    pub fn swap_worst(&self) -> Duration {
        self.swap_worst
    }

    /// Frames a second, as the last second measured them.
    pub fn measured(&mut self, fps: f64) {
        self.fps = fps;
    }

    /// A new second: its longest swap so far is none.
    pub fn new_second(&mut self) {
        self.swap_worst = Duration::ZERO;
    }

    /// An output with its own clock paces the ME (or none does any longer); the frame rate stays.
    pub fn set_clocked(&mut self, on: bool) {
        self.clocked = on;
    }

    /// From one frame to the next at the frame rate.
    pub fn period(&self) -> Duration {
        self.fps_cfg.period()
    }

    /// The show clock's tick for this frame: the master advances it, a follower waits for its next one (in time with
    /// the master).
    pub fn next_tick(&mut self) {
        self.tick = if self.master { self.clock.advance(self.fps_cfg) } else { self.clock.wait_after(self.tick.n, self.fps_cfg) };
    }

    /// The time since the last frame, and the frames missed since: the display's refreshes without a new picture where
    /// they are known, else a frame later than 1.5 periods.
    pub fn since_last(&mut self, window: Option<&OutSurface>) -> (Duration, u32) {
        let dt = self.last.elapsed();
        self.last = Instant::now();
        let pace = self.pace(window);
        let missed = std::mem::take(&mut self.refreshes_missed);
        let missed = if self.linked { missed } else if dt > pace.mul_f64(1.5) { ((dt.as_secs_f64() / pace.as_secs_f64()).round() as u32).saturating_sub(1).max(1) } else { 0 };
        (dt, missed)
    }

    /// The output window's display sets this ME's pace (its swap waits for the refresh).
    pub fn vsynced(&self, window: Option<&OutSurface>) -> bool {
        self.master && window.is_some() && self.vsync && !self.clocked && (self.linked || self.swap_took > Duration::from_millis(2))
    }

    /// From one frame to the next: the display's refreshes if its window sets the pace, else the frame rate.
    pub fn pace(&self, window: Option<&OutSurface>) -> Duration {
        match window {
            Some(w) if w.hz() > 0.0 && self.vsynced(window) => Duration::from_secs_f64(w.interval(self.fps_cfg) as f64 / w.hz()),
            _ => self.period(),
        }
    }

    /// The output window's display does not refresh a whole number of times per frame (None: it does, or none).
    pub fn wrong_hz(&self, window: Option<&OutSurface>) -> Option<f64> {
        window.map(|w| w.hz()).filter(|hz| *hz > 0.0 && !self.clocked && refreshes(*hz, self.fps_cfg).is_none())
    }

    /// The same, where the window does not set the pace itself (a window that does is even at any rate).
    pub fn uneven_hz(&self, window: Option<&OutSurface>) -> Option<f64> {
        window.map(|w| w.hz()).filter(|hz| *hz > 0.0 && !self.vsynced(window) && refreshes(*hz, self.fps_cfg).is_none())
    }

    /// After the frame: the master waits until its next one is due, unless an output or the display paced it
    /// already; a follower waits for the clock's next tick instead (at the start of its next frame).
    pub fn wait(&mut self, window: Option<&OutSurface>) {
        if !self.master || self.clocked || self.vsynced(window) {
            self.paced = (Instant::now(), FrameTime::new(0, self.fps_cfg));
            return;
        }
        let now = Instant::now();
        // (another rate: from now on)
        let (start, frames) = if self.paced.1.rate == self.fps_cfg { self.paced } else { (now, FrameTime::new(0, self.fps_cfg)) };
        let frames = frames.plus(1);
        let next = start + frames.since_zero();
        self.paced = (start, frames);
        if next > now {
            std::thread::sleep(next - now);
        } else if now - next > self.fps_cfg.period() {
            // too far behind: start over instead of rushing frames
            self.paced = (now, FrameTime::new(0, self.fps_cfg));
        }
    }

    /// Another frame rate for the show (an output with a clock keeps its own).
    pub fn set_fps(&mut self, fps: Rate) {
        self.fps_default = fps;
        if !self.clocked {
            self.fps_cfg = fps;
        }
    }

    /// The outputs changed: `rate` is that of one with its own clock; `kept_card`: a failed card's rate stays.
    pub fn follow(&mut self, rate: Option<Rate>, kept_card: bool) {
        self.clocked = rate.is_some();
        self.fps_cfg = rate.or(kept_card.then_some(self.fps_cfg)).unwrap_or(self.fps_default);
    }

    /// The output window was shown or hidden: what was known of its display is not.
    pub fn window_changed(&mut self) {
        self.linked = false;
        self.swap_delay = SwapDelay::default();
        self.link = None;
        self.link_again = None;
    }

    /// Presents framebuffer `fbo` (`size`) in the output window. The display's refresh is waited for first where
    /// that is possible; the swap (which would hold ANGLE's lock while it waits, and so every scene) then finds a free
    /// buffer.
    pub fn swap(&mut self, gl: &OffscreenGlContext, win: &OutSurface, fbo: GLuint, (w, h): (i32, i32)) -> Result<(), String> {
        let t = Instant::now();
        self.linked = self.vsync && !self.clocked && self.wait_refresh(win);
        if self.linked && !self.swap_delay.delay().is_zero() {
            gl::without_turn(|| std::thread::sleep(self.swap_delay.delay()));
        }
        let swap = Instant::now();
        let interval = if !self.vsync || self.clocked { 0 } else if self.linked { 1 } else { win.interval(self.fps_cfg) };
        let (ww, wh) = win.size();
        let res = gl.present_from(&win.surface, ww, wh, fbo, w, h, Some(interval));
        self.swap_took = t.elapsed();
        if self.linked {
            let waited = swap.elapsed();
            self.swap_worst = self.swap_worst.max(waited);
            self.swap_delay.swapped(waited, Duration::from_secs_f64(1.0 / Some(win.hz()).filter(|hz| *hz > 0.0).unwrap_or(60.0)));
        }
        if res.is_err() {
            // no swap paces the next frame
            self.swap_took = Duration::ZERO;
        }
        res
    }

    /// Waits for the refresh the next frame is for; false: not possible here (the swap has to wait).
    fn wait_refresh(&mut self, win: &OutSurface) -> bool {
        let Some((id, open)) = win.refreshes() else { return false };
        if self.link_again.is_some_and(|t| Instant::now() < t) {
            return false;
        }
        if self.link.as_ref().is_none_or(|l| l.0 != id) {
            self.link = None;
            self.link = open(id).map(|l| (id, l));
        }
        let n = win.interval(self.fps_cfg) as u64;
        let more = self.link.as_mut().and_then(|l| gl::without_turn(|| l.1.wait(n)));
        self.link_again = None;
        if let Some(more) = more {
            self.refreshes_missed = more.div_ceil(n.max(1)) as u32;
        } else {
            self.link = None;
            self.link_again = Some(Instant::now() + Duration::from_secs(2));
        }
        more.is_some()
    }
}

/// How many refreshes a frame lasts, if it is a whole number (59.94 Hz counts as 60).
pub fn refreshes(hz: f64, rate: Rate) -> Option<u32> {
    let fps = rate.fps();
    let n = (hz / fps).round();
    (n >= 1.0 && (hz - n * fps).abs() <= 0.1 * n).then_some(n as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(n: u32) -> Rate {
        Rate::per_second(n)
    }

    #[test]
    fn a_card_sets_the_rate_and_keeps_it_while_down() {
        let mut p = Pacing::new(Default::default(), true, r(60), Some(r(50)), false);
        assert_eq!((p.fps_cfg, p.clocked), (r(50), true));
        p.set_fps(r(30));
        assert_eq!(p.fps_cfg, r(50), "the card's clock stays");
        p.follow(None, true);
        assert_eq!((p.fps_cfg, p.clocked), (r(50), false), "a failed card's rate stays");
        p.follow(None, false);
        assert_eq!(p.fps_cfg, r(30));
    }

    #[test]
    fn whole_refreshes() {
        assert_eq!(refreshes(60.0, r(60)), Some(1));
        assert_eq!(refreshes(59.94, r(60)), Some(1));
        assert_eq!(refreshes(120.0, r(60)), Some(2));
        assert_eq!(refreshes(60.0, r(50)), None);
    }

    #[test]
    fn late_frames_count_as_missed() {
        let mut p = Pacing::new(Default::default(), true, r(50), None, false);
        p.last = Instant::now() - Duration::from_millis(60);
        assert_eq!(p.since_last(None).1, 2, "three periods: two missed");
        assert_eq!(p.since_last(None).1, 0);
    }
}
