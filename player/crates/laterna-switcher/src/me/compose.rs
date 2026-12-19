//! Composing a frame: every feed, and the program and preview shrunk into the multiview's slot.

use laterna_base_gl::{self as gl, GLuint};

use super::me::{Me, Textures};

impl Me {
    /// Every feed composed; the program also into the multiview's slot, before the brightness.
    pub(super) fn compose_feeds(&mut self, mix: f64, tex: &Textures) {
        let keep = (1.0 - self.program.transition.ftb()) as f32;
        let mut layers = vec![];
        if let Some(t) = tex.pgm {
            layers.push((t, (1.0 - mix) as f32));
        }
        if let (Some(t), true) = (tex.pvw, self.program.transition.running()) {
            layers.push((t, mix as f32));
        }
        let keys: Vec<Option<(GLuint, f32)>> = self.keys.iter().zip(&tex.keys).map(|(d, t)| Some(((*t)?, d.state.level() as f32))).collect();
        let size = (self.width, self.height);
        self.feeds.compose_program(&self.mixer, &self.gl.gl, self.gl.fbo, size, keep, &layers, &keys);
        self.multiview_program();
        self.feeds.finish(&self.mixer, &self.gl.gl, self.gl.fbo, size, keep, self.brightness, &layers, &keys);
    }

    /// The program for the multiview, shrunk into a slot that is neither the newest nor being read: before the brightness, so
    /// that the multiview can be judged while the outputs are dark.
    pub(super) fn multiview_program(&mut self) {
        self.tile = self.frames.ring.begin_write(&self.gl.gl).unwrap_or(0);
        self.shrink(self.gl.fbo, self.tiles[self.tile].0.fbo);
    }

    /// A full frame into a texture of the multiview's tile size.
    pub(super) fn shrink(&self, from: GLuint, to: GLuint) {
        let g = &self.gl.gl;
        let (w, h, tw, th) = (self.width, self.height, self.frames.tex_w, self.frames.tex_h);
        let filter = if (tw, th) == (w, h) { gl::NEAREST } else { gl::LINEAR };
        unsafe {
            (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, from);
            (g.BindFramebuffer)(gl::DRAW_FRAMEBUFFER, to);
            (g.BlitFramebuffer)(0, 0, w, h, 0, 0, tw, th, gl::COLOR_BUFFER_BIT, filter as u32);
        }
    }

    /// The rest of the frame for the multiview: the preview (with what the next take shows) beside the program; then the
    /// sources' frames are released.
    pub(super) fn multiview(&mut self, tex: &Textures) {
        let g = &self.gl.gl;
        let (w, h) = (self.width, self.height);
        if let Some(t) = tex.pvw {
            self.mixer.weighted_sum(g, self.pvw_full.fbo, w, h, &[(t, 1.0)]);
            // what the next take shows: the keys that stay on, and the tied ones switched
            let after: Vec<(GLuint, f32)> = self.keys.iter().zip(&tex.keys).filter(|(d, _)| d.state.on() != d.state.tie()).filter_map(|(_, t)| Some(((*t)?, 1.0))).collect();
            self.mixer.over(g, self.pvw_full.fbo, w, h, &after);
            self.shrink(self.pvw_full.fbo, self.tiles[self.tile].1.fbo);
        }
        unsafe { (g.BindFramebuffer)(gl::FRAMEBUFFER, self.gl.fbo) };
        // fences, no glFinish: the multiview's GPU waits for this frame, the sources' GPUs for these reads
        for src in self.sources() {
            src.release(g, self.reader);
        }
        self.frames.ring.publish(g, self.tile, tex.pvw.is_some());
    }
}
