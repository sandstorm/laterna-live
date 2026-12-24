//! `MultiviewThread`: the thread's state and its frames.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use arc_swap::ArcSwap;
use laterna_base_gl::{self as gl, OffscreenGlContext, Picture, ShareGroup};
use laterna_core::api::handle::SwitcherHandle;
use laterna_core::api::snapshot::MultiviewView;

use crate::clock::{Clock, FrameRate, Tick};
use crate::frames::{Frames, MAX_SCALE};
use crate::outputs::{Outputs, OutputsCmd};
use crate::render::multiview::{rows_size, Multiview};
use crate::source::catch;
use super::handle::{Captured, Cmd, MultiviewSettings};

/// After a picture that could not be drawn: the next one.
const RETRY: Duration = Duration::from_secs(1);

/// The multiview's thread. Field order = drop order: everything made with the context before it.
pub(super) struct MultiviewThread {
    outputs: Outputs,
    /// The picture, made when the first output or capture wants it, and anew when an ME was started again.
    drawn: Option<Multiview>,
    frames: Vec<Arc<Frames>>,
    /// Who waits for the next picture (P, a screenshot).
    captures: Vec<Sender<Captured>>,
    /// Where the snapshot comes from.
    show: SwitcherHandle,
    clock: Arc<Clock>,
    /// The show's frame rate: without ticks (their ME is gone) it goes on at this one.
    frame_rate: FrameRate,
    tick: Tick,
    /// Pictures so far.
    index: u64,
    /// Drawing failed: why, and when it is tried again.
    failed: Option<(String, Instant)>,
    views: Arc<ArcSwap<MultiviewView>>,
    mark: Arc<AtomicU64>,
    /// Ticks since someone looks at it (an output, a window, a capture); 0: nobody, the MEs write no tiles.
    seen_for: u32,
    gl: OffscreenGlContext,
}

/// Ticks after the MEs write tiles again before a capture is taken: older tiles may be in the ring.
const FRESH_AFTER: u32 = 4;

impl MultiviewThread {
    /// The thread's state, made in a GL turn; with serialized GL its context is current only during a turn.
    pub(super) fn new(group: ShareGroup, settings: MultiviewSettings, asked: Receiver<OutputsCmd>, views: Arc<ArcSwap<MultiviewView>>, mark: Arc<AtomicU64>) -> Result<MultiviewThread, String> {
        let MultiviewSettings { frames, routes, ports, clock, frame_rate, show } = settings;
        let outputs = Outputs::open(None, &routes, ports, asked);
        let guard = gl::serial();
        let gl = OffscreenGlContext::new_shared(&group, 16, 16)?;
        if guard.is_some() {
            gl.release_current();
        }
        Ok(MultiviewThread { outputs, drawn: None, frames, captures: vec![], show, clock, frame_rate, tick: Tick::default(), index: 0, failed: None, views, mark, seen_for: 0, gl })
    }

    /// A picture at every tick of the show clock, until told to quit.
    pub(super) fn run(mut self, received: Receiver<Cmd>) {
        loop {
            self.mark.fetch_add(0x100, Ordering::Relaxed);
            // (above 30 fps every second tick: the live picture comes first; the MEs write their tiles for those only; none
            // while nobody looks)
            let seen = self.outputs.routes().next().is_some() || !self.captures.is_empty();
            self.seen_for = if seen { self.seen_for.saturating_add(1) } else { 0 };
            let stride = if !seen { 0 } else if self.frame_rate.fps() > 31.0 { 2 } else { 1 };
            for frames in &self.frames {
                frames.stride.store(stride, Ordering::Relaxed);
            }
            self.tick = self.clock.wait_after(self.tick.n + stride.max(1) as u64 - 1, self.frame_rate);
            let _turn = self.gl.turn();
            if self.follow_commands(&received) {
                break;
            }
            self.failed.take_if(|(_, again)| Instant::now() >= *again);
            if self.failed.is_none() {
                if let Err(e) = catch(|| self.frame()).and_then(|drawn| drawn) {
                    self.draw_failed(e);
                }
            }
            self.publish_view();
        }
        let _turn = self.gl.turn();
        self.outputs.close(&self.gl);
        self.forget_drawn();
    }

    /// What it was told since the last picture; true: quit.
    fn follow_commands(&mut self, received: &Receiver<Cmd>) -> bool {
        for command in received.try_iter() {
            match command {
                Cmd::Frames(frames) => {
                    self.forget_drawn();
                    self.frames = frames;
                }
                Cmd::FrameRate(rate) => self.frame_rate = rate,
                Cmd::Capture(to) => self.captures.push(to),
                Cmd::Quit => return true,
            }
        }
        let size = self.drawn.as_ref().map_or_else(|| rows_size(self.frames.iter().map(|f| (f.width, f.height))), Multiview::size);
        if let Err(e) = catch(|| self.outputs.follow_commands(&self.gl, size, self.frame_rate)) {
            log::warn!("multiview: {}", e);
        }
        self.outputs.retry_step(&self.gl);
        false
    }

    /// One picture to every output, if there is one; to those who wait for a capture too.
    fn frame(&mut self) -> Result<(), String> {
        let shown = self.outputs.routes().next().is_some();
        // (a capture alone waits until the MEs wrote tiles again: older ones may be in the ring)
        if !shown && (self.captures.is_empty() || self.seen_for < FRESH_AFTER) {
            return Ok(());
        }
        let scale = self.scale_wanted();
        if self.drawn.as_ref().is_some_and(|drawn| drawn.scale() != scale) {
            self.forget_drawn();
        }
        let g = &self.gl.gl;
        let drawn = match &mut self.drawn {
            Some(drawn) => drawn,
            none => none.insert(Multiview::new(&self.gl, self.frames.clone(), scale)?),
        };
        drawn.draw(&self.gl, &self.show.snapshot());
        // the picture is a copy: the MEs need not wait for the outputs
        drawn.done(g);
        self.index += 1;
        let picture = Picture::whole(drawn.fbo(), drawn.size());
        self.outputs.draw_test_images(&self.gl, self.tick.seconds(), self.frame_rate);
        self.outputs.present(&self.gl, self.index, |_| picture);
        let gl = &self.gl;
        // none of its windows sets a pace
        self.outputs.present_windows(gl, |_| picture, |window, picture| gl.present(&window.surface, window.size(), picture, 0));
        if !self.captures.is_empty() {
            let (width, height) = drawn.size();
            let rgba = drawn.read_rgba(&self.gl);
            for to in self.captures.drain(..) {
                let _ = to.send(Captured { width: width as u32, height: height as u32, rgba: rgba.clone() });
            }
        }
        Ok(())
    }

    fn draw_failed(&mut self, error: String) {
        if self.views.load().error.is_none() {
            log::warn!("multiview: {} (the MEs go on)", error);
        }
        self.failed = Some((error, Instant::now() + RETRY));
    }

    /// How many times its layout the multiview is drawn: as sharp as its largest window or output shows it (it fits in),
    /// at most MAX_SCALE.
    fn scale_wanted(&self) -> i32 {
        let layout = rows_size(self.frames.iter().map(|f| (f.width, f.height)));
        let shown = |(w, h): (i32, i32)| (w as f64 / layout.0 as f64).min(h as f64 / layout.1 as f64);
        let largest = self.outputs.shown_sizes().into_iter().map(|(_, size)| shown(size)).fold(1.0, f64::max);
        // (a little smaller than shown is sharp enough)
        ((largest - 0.15).ceil() as i32).clamp(1, MAX_SCALE)
    }

    fn forget_drawn(&mut self) {
        if let Some(mut drawn) = self.drawn.take() {
            drawn.delete(&self.gl.gl);
        }
    }

    fn publish_view(&self) {
        let error = self.failed.as_ref().map(|(error, _)| error.clone());
        self.views.store(Arc::new(MultiviewView { down: self.outputs.down(), retry_in: self.outputs.retry_in(), error }));
    }
}
