//! Composing a frame: every feed, and the program and preview shrunk into the multiview's tiles.

use laterna_base_gl::{self as gl, GLuint};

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
        let keys: Vec<Option<(GLuint, f32)>> = self.dsks.iter().zip(&textures.keys).map(|(key, texture)| Some(((*texture)?, key.state.level() as f32))).collect();
        let size = (self.width, self.height);
        self.feeds.compose_program(&self.mixer, &self.gl.gl, self.gl.fbo, size, keep, &layers, &keys);
        self.multiview.program(&self.gl.gl, self.gl.fbo);
        self.feeds.finish(&self.mixer, &self.gl.gl, self.gl.fbo, size, keep, self.brightness.get() as f64, &layers, &keys);
    }

    /// The rest of the frame for the multiview: the preview (with what the next take shows) beside the program; then the
    /// sources' frames are released.
    pub(super) fn multiview(&mut self, textures: &Textures) {
        let g = &self.gl.gl;
        let (width, height) = (self.width, self.height);
        if let Some(pvw) = textures.pvw {
            let target = self.multiview.preview_target();
            self.mixer.weighted_sum(g, target, width, height, &[(pvw, 1.0)]);
            // what the next take shows: the keys that stay on, and the tied ones switched
            let on_after_take = self.dsks.iter().zip(&textures.keys).filter(|(key, _)| key.state.on() != key.state.tie());
            let after: Vec<(GLuint, f32)> = on_after_take.filter_map(|(_, texture)| Some(((*texture)?, 1.0))).collect();
            self.mixer.over(g, target, width, height, &after);
            self.multiview.preview(g);
        }
        unsafe { (g.BindFramebuffer)(gl::FRAMEBUFFER, self.gl.fbo) };
        // fences, no glFinish: the multiview's GPU waits for this frame, the sources' GPUs for these reads
        for source in self.sources() {
            source.release(g, self.reader);
        }
        self.multiview.publish(g, textures.pvw.is_some());
    }
}
