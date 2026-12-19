//! Composing a frame: every feed, and the program and preview shrunk into the multiview's slot.

use laterna_base_gl::{self as gl, GLuint};

use super::me::{Me, Textures};

impl Me {
    /// Every feed composed; the program also into the multiview's slot, before the brightness.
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
        self.multiview_program();
        self.feeds.finish(&self.mixer, &self.gl.gl, self.gl.fbo, size, keep, self.brightness.get() as f64, &layers, &keys);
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
        let (width, height, tile_width, tile_height) = (self.width, self.height, self.frames.tex_w, self.frames.tex_h);
        let filter = if (tile_width, tile_height) == (width, height) { gl::NEAREST } else { gl::LINEAR };
        unsafe {
            (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, from);
            (g.BindFramebuffer)(gl::DRAW_FRAMEBUFFER, to);
            (g.BlitFramebuffer)(0, 0, width, height, 0, 0, tile_width, tile_height, gl::COLOR_BUFFER_BIT, filter as u32);
        }
    }

    /// The rest of the frame for the multiview: the preview (with what the next take shows) beside the program; then the
    /// sources' frames are released.
    pub(super) fn multiview(&mut self, textures: &Textures) {
        let g = &self.gl.gl;
        let (width, height) = (self.width, self.height);
        if let Some(pvw) = textures.pvw {
            self.mixer.weighted_sum(g, self.pvw_full.fbo, width, height, &[(pvw, 1.0)]);
            // what the next take shows: the keys that stay on, and the tied ones switched
            let on_after_take = self.dsks.iter().zip(&textures.keys).filter(|(key, _)| key.state.on() != key.state.tie());
            let after: Vec<(GLuint, f32)> = on_after_take.filter_map(|(_, texture)| Some(((*texture)?, 1.0))).collect();
            self.mixer.over(g, self.pvw_full.fbo, width, height, &after);
            self.shrink(self.pvw_full.fbo, self.tiles[self.tile].1.fbo);
        }
        unsafe { (g.BindFramebuffer)(gl::FRAMEBUFFER, self.gl.fbo) };
        // fences, no glFinish: the multiview's GPU waits for this frame, the sources' GPUs for these reads
        for source in self.sources() {
            source.release(g, self.reader);
        }
        self.frames.ring.publish(g, self.tile, textures.pvw.is_some());
    }
}
