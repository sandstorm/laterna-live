//! The frame sent to every output and to the output window; one that fails is closed and listed as down.

use std::time::{Duration, Instant};

use laterna_core::ports::OutputError;
use laterna_core::show::route::{describe, Sink};

use crate::me::feeds::feed_key;
use crate::me::me::Me;

impl Me {
    /// Each output its feed (or the test image).
    pub(in crate::me) fn present_outputs(&mut self) {
        let outputs = &mut self.outputs;
        outputs.identify.draw(&self.gl.gl, self.pacing.tick().seconds(), self.pacing.frame_rate(), self.gl.fbo);
        let fbos: Vec<_> = outputs.list.iter().map(|(r, _)| outputs.identify.of(&r.sink).map(|(fbo, _)| fbo).unwrap_or_else(|| self.feeds.fbo(feed_key(r), self.gl.fbo))).collect();
        let mut failed = vec![];
        for (i, ((_, output), fbo)) in outputs.list.iter_mut().zip(fbos).enumerate() {
            if let Err(e) = output.present(&self.gl, fbo, self.age.frames) {
                failed.push((i, e));
            }
        }
        for (i, e) in failed.into_iter().rev() {
            self.output_failed(i, e);
        }
    }

    /// The output at `i` failed on air: closed and listed as down; the ME goes on.
    fn output_failed(&mut self, i: usize, e: OutputError) {
        let (route, mut output) = self.outputs.list.remove(i);
        output.close(&self.gl);
        output.retire();
        log::warn!("{}: OUTPUT DOWN: {}: {} (the ME goes on)", self.name, describe(&route), e);
        if matches!(e, OutputError::Reopen(_)) {
            self.outputs.reopen.now();
        } else {
            self.outputs.reopen.failed();
        }
        self.outputs.down.push((route, e));
        self.pacing.set_clocked(self.outputs.frame_rate().is_some());
    }

    /// The output window (HDMI): with vsync (unless DeckLink clocks the ME) the swap paces the ME.
    /// A window that fails is tried again every second.
    pub(in crate::me) fn present_window(&mut self) {
        let fbo = self.outputs.identify.of(&Sink::Window).map(|(fbo, _)| fbo).unwrap_or_else(|| self.feeds.fbo(self.feeds.window, self.gl.fbo));
        let Some(window) = self.outputs.window.clone() else { return };
        let (width, height) = window.size();
        if width == 0 || height == 0 || self.outputs.window_down.as_ref().is_some_and(|(_, again)| Instant::now() < *again) {
            return;
        }
        match self.pacing.swap(&self.gl, &window, fbo, (self.width, self.height)) {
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
