//! Composing a frame: every feed, and the program and preview shrunk into the multiview's tiles.

use laterna_base_gl as gl;

use super::me::{Me, Textures};

impl Me {
    /// Every feed composed; the program also into the multiview's tile, before the brightness, so that the multiview
    /// can be judged while the outputs are dark.
    pub(super) fn compose_feeds(&mut self, mix: f64, textures: &Textures) {
        let keep = (1.0 - self.program.transition.ftb()) as f32;
        let mut layers = vec![];
        if let Some(pgm) = textures.pgm {
            layers.push((pgm, (1.0 - mix) as f32));
        }
        if let (Some(pvw), true) = (textures.pvw, self.program.transition.running()) {
            layers.push((pvw, mix as f32));
        }
        let keys = self.key_layers(mix, textures);
        let size = (self.width, self.height);
        self.multiview.next_frame();
        self.feeds.compose_program(&self.mixer, &self.gl.gl, self.gl.fbo, size, keep, &layers, &keys);
        self.multiview.program(&self.gl.gl, self.gl.fbo);
        self.feeds.finish(&self.mixer, &self.gl.gl, self.gl.fbo, size, keep, self.brightness.get() as f64, &layers, &keys);
    }

    /// The rest of the frame for the multiview: the preview (with what the next take shows) beside the program; then the
    /// sources' frames are released.
    pub(super) fn multiview(&mut self, textures: &Textures) {
        let g = &self.gl.gl;
        let (width, height) = (self.width, self.height);
        if let (Some(pvw), true) = (textures.pvw, self.multiview.is_due()) {
            let target = self.multiview.preview_target();
            self.mixer.weighted_sum(g, target, width, height, &[(pvw, 1.0)]);
            self.mixer.over(g, target, width, height, &self.key_layers_after_take(textures));
            self.multiview.preview(g);
        }
        unsafe { (g.BindFramebuffer)(gl::FRAMEBUFFER, self.gl.fbo) };
        // fences, no glFinish: the multiview's GPU waits for this frame, the sources' GPUs for these reads
        for source in self.sources().chain(self.timeline_keys.iter().map(|key| &key.source)) {
            source.release(g, self.reader);
        }
        self.multiview.publish(g, textures.pvw.is_some());
    }
}
