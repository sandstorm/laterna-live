//! A frame sent to every output and window; one that fails is closed and listed as down.

use laterna_base_gl::{OffscreenGlContext, Picture};
use laterna_show_types::time::ShowSeconds;
use laterna_core::ports::OutputError;
use laterna_core::show::routing::route::{describe, Route};

use crate::clock::FrameRate;
use super::outputs::Outputs;
use super::presented_window::PresentedWindow;

impl Outputs {
    /// The test images of this moment (`time`: the show clock's) and the delay test's flashes, before the frame is presented.
    pub fn draw_test_images(&mut self, gl: &OffscreenGlContext, time: ShowSeconds, rate: FrameRate) {
        self.identify.draw(&gl.gl, time, rate, gl.fbo);
        self.flash.frame(&gl.gl, time, rate);
    }

    /// Each output (not the windows) the `picture` of its route, or the test image; `index`: the frame's number, from 1.
    /// False: one failed.
    pub fn present(&mut self, gl: &OffscreenGlContext, index: u64, picture: impl Fn(&Route) -> Picture) -> bool {
        let mut failed = vec![];
        for (i, (route, output)) in self.list.iter_mut().enumerate() {
            let shown = self.flash.of(route).or_else(|| self.identify.of(route)).or_else(|| self.sections.of(route)).unwrap_or_else(|| picture(route));
            if let Err(e) = output.present(gl, &shown, index) {
                failed.push((i, e));
            }
        }
        let all_well = failed.is_empty();
        for (i, e) in failed.into_iter().rev() {
            self.failed(gl, i, e);
        }
        all_well
    }

    /// The output at `i` failed on air: closed and listed as down; the thread goes on.
    fn failed(&mut self, gl: &OffscreenGlContext, i: usize, e: OutputError) {
        let (route, mut output) = self.list.remove(i);
        output.close(gl);
        output.retire();
        log::warn!("{}: OUTPUT DOWN: {}: {} (the show goes on)", self.name(), describe(&route), e);
        if matches!(e, OutputError::Reopen(_)) {
            self.reopen.now();
        } else {
            self.reopen.failed();
        }
        self.down.push((route, e));
    }

    /// Each window the `picture` of its route, or the test image. `paced` presents to the one that may set the pace
    /// (`Windows::pacing`), last; the others are never waited for.
    pub fn present_windows(&mut self, gl: &OffscreenGlContext, picture: impl Fn(&Route) -> Picture, mut paced: impl FnMut(&PresentedWindow, &Picture) -> Result<(), String>) {
        let pacing = self.windows.pacing().cloned();
        let sets_pace = |window: &PresentedWindow| pacing.as_ref().is_some_and(|pacing| std::ptr::eq(&**pacing, window));
        let mut order: Vec<usize> = (0..self.windows.list.len()).collect();
        order.sort_by_key(|i| self.windows.list[*i].presented.as_deref().is_some_and(&sets_pace));
        for i in order {
            let window = &mut self.windows.list[i];
            let Some(presented) = window.due() else { continue };
            let route = &window.route;
            let shown = self.flash.of(route).or_else(|| self.identify.of(route)).or_else(|| self.sections.of(route)).unwrap_or_else(|| picture(route));
            let result = if sets_pace(&presented) { paced(&presented, &shown) } else { gl.present(&presented.surface, presented.size(), &shown, 0) };
            if result.is_err() {
                // the rest of the frame needs the context, not the window
                gl.make_current_surfaceless();
            }
            if let Some(said) = window.presented(result) {
                let line = format!("{}: {}: {}", super::presenter::name(self.me.as_ref()), describe(&window.route), said);
                log::log!(if window.down.is_some() { log::Level::Warn } else { log::Level::Info }, "{}", line);
            }
        }
    }
}
