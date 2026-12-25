//! A render into the frame ring: as it is, scaled up to the output size, or (capped with a blend) crossfaded from the
//! render before.

use laterna_base_gl::{self as gl, Gl, GLuint, RenderTarget};

use crate::render::mixer::Mixer;
use super::renderer::Renderer;

impl Renderer {
    /// The newest render into ring frame `ring_index`: as it is, scaled up to the output size, or (capped with a
    /// blend) crossfaded from the render before.
    pub(super) fn copy_out(&mut self, ring_index: usize, due: bool, interval: f64) -> Result<(), String> {
        let scaled = self.render != self.size;
        if (scaled || self.settings.cap.blend) && self.mixer.is_none() {
            self.mixer = Some(Mixer::new(&self.ctx.gl)?);
        }
        let to = self.ring[ring_index].fbo;
        if self.settings.cap.blend && self.settings.cap.fps > 0.0 {
            self.keep_for_blend(due)?;
            self.blend_into(to, interval)?;
        } else {
            let g = &self.ctx.gl;
            if let Some((previous, newest)) = self.blend.take() {
                previous.delete(g);
                newest.delete(g);
            }
            if scaled {
                self.mixer.as_ref().unwrap().upscale(g, to, self.size.0, self.size.1, self.work.texture, self.dither, self.dither_seed());
            } else {
                blit(g, self.work.fbo, to, self.render);
            }
        }
        unsafe { (self.ctx.gl.BindFramebuffer)(gl::FRAMEBUFFER, self.work.fbo) };
        Ok(())
    }

    /// A new render (`due`) becomes the newest of the blend pair, the newest the previous; the very first is both.
    fn keep_for_blend(&mut self, due: bool) -> Result<(), String> {
        let g = &self.ctx.gl;
        let (width, height) = self.render;
        if self.blend.is_none() {
            self.blend = Some((RenderTarget::new(g, width, height)?, RenderTarget::new(g, width, height)?));
        }
        let (previous, newest) = self.blend.as_mut().unwrap();
        if due {
            std::mem::swap(previous, newest);
            blit(g, self.work.fbo, newest.fbo, self.render);
            if self.first {
                blit(g, self.work.fbo, previous.fbo, self.render);
            }
        }
        Ok(())
    }

    /// The crossfade from the previous render to the newest, as far as the interval has gone, into `to` (scaled up
    /// through `mid` if the scene renders smaller).
    fn blend_into(&mut self, to: GLuint, interval: f64) -> Result<(), String> {
        let g = &self.ctx.gl;
        let (width, height) = self.render;
        let progress = (self.rendered.map_or(0.0, |rendered| self.tick.at.seconds_since(rendered)) / interval).clamp(0.0, 1.0) as f32;
        let (previous, newest) = self.blend.as_ref().unwrap();
        let pair = [(previous.texture, 1.0 - progress), (newest.texture, progress)];
        let mixer = self.mixer.as_ref().unwrap();
        if self.render == self.size {
            mixer.weighted_sum(g, to, width, height, &pair);
            return Ok(());
        }
        if self.mid.is_none() {
            self.mid = Some(RenderTarget::new(g, width, height)?);
        }
        let mid = self.mid.as_ref().unwrap();
        mixer.weighted_sum(g, mid.fbo, width, height, &pair);
        mixer.upscale(g, to, self.size.0, self.size.1, mid.texture, self.dither, self.dither_seed());
        Ok(())
    }

    /// The dither's noise, another each tick.
    fn dither_seed(&self) -> f32 {
        (self.tick.n % 997) as f32 * 0.618
    }
}

/// Copies a picture of `size` from one framebuffer to another, pixel for pixel.
fn blit(g: &Gl, from: GLuint, to: GLuint, (width, height): (i32, i32)) {
    unsafe {
        (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, from);
        (g.BindFramebuffer)(gl::DRAW_FRAMEBUFFER, to);
        (g.BlitFramebuffer)(0, 0, width, height, 0, 0, width, height, gl::COLOR_BUFFER_BIT, gl::NEAREST as u32);
    }
}
