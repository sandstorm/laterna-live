//! The ME's feeds on their way out: each output and window its feed, and the ME's pace as its outputs set it.

use std::sync::Arc;

use laterna_base_gl::Picture;
use laterna_core::show::routing::route::Route;

use super::feeds::feed_key;
use super::me::Me;

impl Me {
    /// Each output its feed; what outputs and windows show of it only in part is cut first.
    pub(super) fn present_outputs(&mut self) {
        self.outputs.draw_test_images(&self.gl, self.pacing.tick().seconds(), self.pacing.frame_rate());
        let (feeds, program, size) = (&self.feeds, self.gl.fbo, (self.width, self.height));
        self.outputs.cut_sections(&self.gl, size, |route| feeds.texture(route));
        let feed = |route: &Route| Picture::whole(feeds.fbo(feed_key(route), program), size);
        if !self.outputs.present(&self.gl, self.age.frames, feed) {
            // (the frame rate stays that of the one that failed)
            self.pacing.set_clocked(self.outputs.frame_rate().is_some());
        }
    }

    /// Each window its feed; with vsync (unless DeckLink clocks the ME) the swap of one of them paces the ME.
    pub(super) fn present_windows(&mut self) {
        let (feeds, program, size) = (&self.feeds, self.gl.fbo, (self.width, self.height));
        let feed = |route: &Route| Picture::whole(feeds.fbo(feed_key(route), program), size);
        let (gl, pacing) = (&self.gl, &mut self.pacing);
        self.outputs.present_windows(gl, feed, |window, picture| pacing.swap(gl, window, picture));
    }

    /// What was asked of the outputs, and the failed ones tried again; then the ME's pace and its feeds follow.
    pub(super) fn outputs_step(&mut self) {
        let pacing_window = |me: &Me| me.outputs.windows().pacing().map(Arc::as_ptr);
        let before = pacing_window(self);
        let routed = self.outputs.follow_commands(&self.gl, (self.width, self.height), self.pacing.frame_rate());
        if self.outputs.retry_step(&self.gl) || routed {
            self.pacing.follow(self.outputs.frame_rate(), self.outputs.misses_a_card());
        }
        if routed {
            self.feeds.drop_unused(&self.gl.gl, self.outputs.routes());
        }
        if pacing_window(self) != before {
            self.pacing.window_changed();
        }
    }
}
