//! A render into the frame ring: as it is, scaled up to the output size, or (capped with a blend) crossfaded from the
//! render before.

use laterna_base_gl::{self as gl, GLuint, RenderTarget};

use crate::render::mixer::Mixer;
use super::renderer::Renderer;

impl Renderer {
    /// The newest render into ring frame `i`: as it is, scaled up to the output size, or (capped with a blend)
    /// crossfaded from the render before.
    pub(super) fn copy_out(&mut self, i: usize, due: bool, interval: f64) -> Result<(), String> {
        let g = &self.ctx.gl;
        let (rw, rh) = self.render;
        let (w, h) = self.size;
        let scaled = self.render != self.size;
        let blit = |from: GLuint, to: GLuint| unsafe {
            (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, from);
            (g.BindFramebuffer)(gl::DRAW_FRAMEBUFFER, to);
            (g.BlitFramebuffer)(0, 0, rw, rh, 0, 0, rw, rh, gl::COLOR_BUFFER_BIT, gl::NEAREST as u32);
        };
        if (scaled || self.cap.blend) && self.mixer.is_none() {
            self.mixer = Some(Mixer::new(g)?);
        }
        let seed = (self.tick.n % 997) as f32 * 0.618;
        let to = self.ring[i].fbo;
        if self.cap.blend && self.cap.fps > 0.0 {
            if self.blend.is_none() {
                self.blend = Some((RenderTarget::new(g, rw, rh)?, RenderTarget::new(g, rw, rh)?));
            }
            let (prev, cur) = self.blend.as_mut().unwrap();
            if due {
                // the newest becomes the previous one; the very first render is both
                std::mem::swap(prev, cur);
                blit(self.work.fbo, cur.fbo);
                if self.first {
                    blit(self.work.fbo, prev.fbo);
                }
            }
            let k = (self.rendered.map_or(0.0, |r| self.tick.at.seconds_since(r)) / interval).clamp(0.0, 1.0) as f32;
            let mx = self.mixer.as_ref().unwrap();
            let pair = [(prev.texture, 1.0 - k), (cur.texture, k)];
            if scaled {
                if self.mid.is_none() {
                    self.mid = Some(RenderTarget::new(g, rw, rh)?);
                }
                let m = self.mid.as_ref().unwrap();
                mx.weighted_sum(g, m.fbo, rw, rh, &pair);
                mx.upscale(g, to, w, h, m.texture, self.dither, seed);
            } else {
                mx.weighted_sum(g, to, w, h, &pair);
            }
        } else {
            if let Some((a, b)) = self.blend.take() {
                a.delete(g);
                b.delete(g);
            }
            if scaled {
                self.mixer.as_ref().unwrap().upscale(g, to, w, h, self.work.texture, self.dither, seed);
            } else {
                blit(self.work.fbo, to);
            }
        }
        unsafe { (g.BindFramebuffer)(gl::FRAMEBUFFER, self.work.fbo) };
        Ok(())
    }
}
