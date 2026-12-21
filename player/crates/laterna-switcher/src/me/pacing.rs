//! When an ME renders its next frame. The leader ME advances the show clock at the start of each frame, a follower
//! waits for the clock's next tick. The leader's frames are paced by a DeckLink card's clock (its present blocks),
//! by the display of one of its windows (`Windows::pacing`: its swap waits for the refresh, or the display link does), or by the system clock
//! at the frame rate. Where the display's refreshes are known, those that came without a new picture are the frames
//! missed.

use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_algo_frametime::SwapDelay;
use laterna_base_gl::{self as gl, OffscreenGlContext, Picture};
use laterna_core::api::me_view::{DisplayFit, Fit};
use laterna_core::ports::DisplayRefreshes;

use crate::clock::{Clock, ClockRole, FrameTime, FrameRate, Tick};
use crate::outputs::OutSurface;

/// When the ME's next frame is due, and what paced the last one.
pub struct Pacing {
    clock: Arc<Clock>,
    /// this ME advances the show clock, or waits for its ticks
    clock_role: ClockRole,
    /// the show clock's tick of this frame
    tick: Tick,
    /// frames a second, measured
    fps: f64,
    /// the frame rate it aims at: an output's clock, else `show_rate`
    target_rate: FrameRate,
    /// the show's (or the ME's own) frame rate
    show_rate: FrameRate,
    /// an output (DeckLink) clocks the ME
    clocked: bool,
    /// the output window's swaps wait for the display
    vsync: bool,
    /// how long the last swap of the output window took (long: it waited for the display)
    swap_took: Duration,
    /// the last frame waited for the display's refresh itself, not in the swap
    waited_for_refresh: bool,
    /// refreshes of the display that came without a new picture, since the last frame
    refreshes_missed: u32,
    swap_delay: SwapDelay,
    /// the longest a swap itself took in this second
    swap_worst: Duration,
    /// the refreshes of the output window's display (its id), while they come
    display_link: Option<(u32, Box<dyn DisplayRefreshes>)>,
    /// no refreshes came: the link is tried again then
    display_link_retry_at: Option<Instant>,
    /// when the last frame began
    last: Instant,
    /// paced by the system clock: since when, and the frames since then (the next is due at their end)
    system_pace: (Instant, FrameTime),
}

impl Pacing {
    pub fn new(clock: Arc<Clock>, clock_role: ClockRole, show_rate: FrameRate, output_rate: Option<FrameRate>, vsync: bool) -> Pacing {
        Pacing {
            clock,
            clock_role,
            tick: Tick::default(),
            fps: 0.0,
            target_rate: output_rate.unwrap_or(show_rate),
            show_rate,
            clocked: output_rate.is_some(),
            vsync,
            swap_took: Duration::ZERO,
            waited_for_refresh: false,
            refreshes_missed: 0,
            swap_delay: SwapDelay::default(),
            swap_worst: Duration::ZERO,
            display_link: None,
            display_link_retry_at: None,
            last: Instant::now(),
            system_pace: (Instant::now(), FrameTime::new(0, show_rate)),
        }
    }

    /// The show clock's tick of this frame.
    pub fn tick(&self) -> Tick {
        self.tick
    }

    /// Frames a second, as measured last.
    pub fn measured_fps(&self) -> f64 {
        self.fps
    }

    /// The frame rate it aims at: an output's clock, else the show's.
    pub fn frame_rate(&self) -> FrameRate {
        self.target_rate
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
        self.target_rate.period()
    }

    /// The show clock's tick for this frame: the leader advances it, a follower waits for its next one (in time with
    /// the leader).
    pub fn next_tick(&mut self) {
        self.tick = if self.clock_role == ClockRole::Leader { self.clock.advance(self.target_rate) } else { self.clock.wait_after(self.tick.n, self.target_rate) };
    }

    /// The time since the last frame, and the frames missed since: the display's refreshes without a new picture where
    /// they are known and count, else a frame later than 1.5 periods.
    pub fn since_last(&mut self, window: Option<&OutSurface>) -> (Duration, u32) {
        let dt = self.last.elapsed();
        self.last = Instant::now();
        let pace = self.pace(window);
        let refreshes_missed = std::mem::take(&mut self.refreshes_missed);
        let missed = if self.waited_for_refresh && self.refreshes_count(window.map_or(0.0, OutSurface::hz)) {
            refreshes_missed
        } else if dt > pace.mul_f64(1.5) {
            ((dt.as_secs_f64() / pace.as_secs_f64()).round() as u32).saturating_sub(1).max(1)
        } else {
            0
        };
        (dt, missed)
    }

    /// Whether a refresh (of a display with `hz`) without a new picture is a missed frame. Not for a follower whose frames the
    /// display does not fit: at 50 fps, 20 of 120 refreshes a second are always left over, and no frame is late.
    fn refreshes_count(&self, hz: f64) -> bool {
        self.clock_role == ClockRole::Leader || refreshes(hz, self.target_rate).is_some()
    }

    /// The output window's display sets this ME's pace (its swap waits for the refresh).
    pub fn vsynced(&self, window: Option<&OutSurface>) -> bool {
        self.clock_role == ClockRole::Leader && window.is_some() && self.vsync && !self.clocked && (self.waited_for_refresh || self.swap_took > Duration::from_millis(2))
    }

    /// From one frame to the next: the display's refreshes if its window sets the pace, else the frame rate.
    pub fn pace(&self, window: Option<&OutSurface>) -> Duration {
        match window {
            Some(window_surface) if window_surface.hz() > 0.0 && self.vsynced(window) => Duration::from_secs_f64(window_surface.interval(self.target_rate) as f64 / window_surface.hz()),
            _ => self.period(),
        }
    }

    /// The output window's display, if it does not refresh a whole number of times per frame: the window sets the
    /// pace (frames come evenly, at the wrong rate) or not (some frames show longer than others).
    pub fn display_fit(&self, window: Option<&OutSurface>) -> Option<DisplayFit> {
        let hz = window.map(OutSurface::hz).filter(|hz| *hz > 0.0 && refreshes(*hz, self.target_rate).is_none())?;
        Some(DisplayFit { hz, fit: if self.vsynced(window) { Fit::Wrong } else { Fit::Uneven } })
    }

    /// After the frame: the leader waits until its next one is due, unless an output or the display paced it
    /// already; a follower waits for the clock's next tick instead (at the start of its next frame).
    pub fn wait(&mut self, window: Option<&OutSurface>) {
        if self.clock_role == ClockRole::Follower || self.clocked || self.vsynced(window) {
            self.system_pace = (Instant::now(), FrameTime::new(0, self.target_rate));
            return;
        }
        let now = Instant::now();
        // (another rate: from now on)
        let (start, frames) = if self.system_pace.1.rate == self.target_rate { self.system_pace } else { (now, FrameTime::new(0, self.target_rate)) };
        let frames = frames.plus(1);
        let next = start + frames.since_zero();
        self.system_pace = (start, frames);
        if next > now {
            std::thread::sleep(next - now);
        } else if now - next > self.target_rate.period() {
            // too far behind: start over instead of rushing frames
            self.system_pace = (now, FrameTime::new(0, self.target_rate));
        }
    }

    /// Another frame rate for the show (an output with a clock keeps its own).
    pub fn set_frame_rate(&mut self, rate: FrameRate) {
        self.show_rate = rate;
        if !self.clocked {
            self.target_rate = rate;
        }
    }

    /// The outputs changed: `rate` is that of one with its own clock; `kept_card`: a failed card's rate stays.
    pub fn follow(&mut self, rate: Option<FrameRate>, kept_card: bool) {
        self.clocked = rate.is_some();
        self.target_rate = rate.or(kept_card.then_some(self.target_rate)).unwrap_or(self.show_rate);
    }

    /// Another window paces the ME, or none: what was known of the display is not.
    pub fn window_changed(&mut self) {
        self.waited_for_refresh = false;
        self.swap_delay = SwapDelay::default();
        self.display_link = None;
        self.display_link_retry_at = None;
    }

    /// Presents `picture` in the output window. The display's refresh is waited for first where
    /// that is possible; the swap (which would hold ANGLE's lock while it waits, and so every scene) then finds a free
    /// buffer.
    pub fn swap(&mut self, gl: &OffscreenGlContext, window: &OutSurface, picture: &Picture) -> Result<(), String> {
        let started = Instant::now();
        self.waited_for_refresh = self.vsync && !self.clocked && self.wait_refresh(window);
        if self.waited_for_refresh && !self.swap_delay.delay().is_zero() {
            gl::without_turn(|| std::thread::sleep(self.swap_delay.delay()));
        }
        let swap_started = Instant::now();
        let interval = if !self.vsync || self.clocked { 0 } else if self.waited_for_refresh { 1 } else { window.interval(self.target_rate) };
        let result = gl.present(&window.surface, window.size(), picture, interval);
        self.swap_took = started.elapsed();
        if self.waited_for_refresh {
            let waited = swap_started.elapsed();
            self.swap_worst = self.swap_worst.max(waited);
            let refresh = Duration::from_secs_f64(1.0 / Some(window.hz()).filter(|hz| *hz > 0.0).unwrap_or(60.0));
            self.swap_delay.swapped(waited, refresh);
        }
        if result.is_err() {
            // neither the swap nor the refresh paces the next frame: the system clock does
            self.swap_took = Duration::ZERO;
            self.waited_for_refresh = false;
        }
        result
    }

    /// Waits for the refresh the next frame is for; false: not possible here (the swap has to wait).
    fn wait_refresh(&mut self, window: &OutSurface) -> bool {
        let Some((display, open)) = window.refreshes() else { return false };
        if self.display_link_retry_at.is_some_and(|again| Instant::now() < again) {
            return false;
        }
        if self.display_link.as_ref().is_none_or(|(linked, _)| *linked != display) {
            self.display_link = None;
            self.display_link = open(display).map(|refreshes| (display, refreshes));
        }
        let per_frame = window.interval(self.target_rate) as u64;
        let extra = self.display_link.as_mut().and_then(|(_, refreshes)| gl::without_turn(|| refreshes.wait(per_frame)));
        self.display_link_retry_at = None;
        if let Some(extra) = extra {
            self.refreshes_missed = extra.div_ceil(per_frame.max(1)) as u32;
        } else {
            self.display_link = None;
            self.display_link_retry_at = Some(Instant::now() + Duration::from_secs(2));
        }
        extra.is_some()
    }
}

/// How many refreshes a frame lasts, if it is a whole number (59.94 Hz counts as 60).
pub fn refreshes(hz: f64, rate: FrameRate) -> Option<u32> {
    let fps = rate.fps();
    let per_frame = (hz / fps).round();
    (per_frame >= 1.0 && (hz - per_frame * fps).abs() <= 0.1 * per_frame).then_some(per_frame as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(n: u32) -> FrameRate {
        FrameRate::per_second(n)
    }

    #[test]
    fn a_card_sets_the_rate_and_keeps_it_while_down() {
        let mut p = Pacing::new(Default::default(), ClockRole::Leader, r(60), Some(r(50)), false);
        assert_eq!((p.target_rate, p.clocked), (r(50), true));
        p.set_frame_rate(r(30));
        assert_eq!(p.target_rate, r(50), "the card's clock stays");
        p.follow(None, true);
        assert_eq!((p.target_rate, p.clocked), (r(50), false), "a failed card's rate stays");
        p.follow(None, false);
        assert_eq!(p.target_rate, r(30));
    }

    #[test]
    fn whole_refreshes() {
        assert_eq!(refreshes(60.0, r(60)), Some(1));
        assert_eq!(refreshes(59.94, r(60)), Some(1));
        assert_eq!(refreshes(120.0, r(60)), Some(2));
        assert_eq!(refreshes(60.0, r(50)), None);
    }

    #[test]
    fn refreshes_left_over_are_no_missed_frames() {
        let pacing = |role| Pacing::new(Default::default(), role, r(50), None, true);
        assert!(!pacing(ClockRole::Follower).refreshes_count(120.0));
        assert!(!pacing(ClockRole::Follower).refreshes_count(60.0));
        assert!(pacing(ClockRole::Follower).refreshes_count(100.0));
        assert!(pacing(ClockRole::Leader).refreshes_count(120.0), "the display sets its pace");
    }

    #[test]
    fn late_frames_count_as_missed() {
        let mut p = Pacing::new(Default::default(), ClockRole::Leader, r(50), None, false);
        p.last = Instant::now() - Duration::from_millis(60);
        assert_eq!(p.since_last(None).1, 2, "three periods: two missed");
        assert_eq!(p.since_last(None).1, 0);
    }
}
