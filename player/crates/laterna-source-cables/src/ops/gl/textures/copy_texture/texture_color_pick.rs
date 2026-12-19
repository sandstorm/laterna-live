//! Ops.Gl.TextureColorPick

use crate::engine::{Builder, Engine, Op, PortId};

/// CGL.PixelReader reads into a PBO behind a fence; the callback (setting the outputs) runs once the
/// fence has passed, after the frame. Here: read at once, deliver before the next frame.
struct TextureColorPick {
    coords: PortId,
    x: PortId,
    y: PortId,
    tex: PortId,
    active: PortId,
    trigger: PortId,
    out: [PortId; 4],
    fb: u32,
    pending: Option<[f64; 4]>,
}

pub fn texture_color_pick(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("update");
    let coords = b.in_string("Coordinates", "Pixel");
    let x = b.in_float("X", 0.0);
    let y = b.in_float("Y", 0.0);
    let tex = b.in_texture("texture");
    let active = b.in_bool("Active", true);
    let trigger = b.out_trigger("trigger");
    let out = [b.out_number("Red"), b.out_number("Green"), b.out_number("Blue"), b.out_number("Alpha")];
    b.before_frame();
    Box::new(TextureColorPick { coords, x, y, tex, active, trigger, out, fb: 0, pending: None })
}

impl Op for TextureColorPick {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if !e.bool(self.active) {
            return;
        }
        let Some(t) = e.texture(self.tex) else { return };
        // a read whose fence has not passed yet blocks new reads
        if self.pending.is_none() {
            let (mut x, mut y) = (e.num(self.x), e.num(self.y));
            if e.get(self.coords).as_str() == "0-1" {
                x = (t.width as f64).min(t.width as f64 * x);
                y = (t.height as f64).min(t.height as f64 * y);
            }
            // ToInt32 (WebGL's GLint conversion)
            let (x, y) = (if x.is_finite() { x.trunc() as i32 } else { 0 }, if y.is_finite() { y.trunc() as i32 } else { 0 });
            let float = !matches!(t.format, crate::texture::PixelFormat::Rgba8);
            let mut px = [0.0f64; 4];
            if x >= 0 && y >= 0 && x < t.width && y < t.height {
                let g = &e.cgl.gl;
                unsafe {
                    if self.fb == 0 {
                        (g.GenFramebuffers)(1, &mut self.fb);
                    }
                    (g.BindFramebuffer)(laterna_base_gl::FRAMEBUFFER, self.fb);
                    (g.FramebufferTexture2D)(laterna_base_gl::FRAMEBUFFER, laterna_base_gl::COLOR_ATTACHMENT0, laterna_base_gl::TEXTURE_2D, t.tex, 0);
                    if float {
                        let mut f = [0f32; 4];
                        (g.ReadPixels)(x, y, 1, 1, laterna_base_gl::RGBA, laterna_base_gl::FLOAT, f.as_mut_ptr() as *mut _);
                        px = f.map(|v| v as f64);
                    } else {
                        let mut u = [0u8; 4];
                        (g.ReadPixels)(x, y, 1, 1, laterna_base_gl::RGBA, laterna_base_gl::UNSIGNED_BYTE, u.as_mut_ptr() as *mut _);
                        px = u.map(|v| v as f64 / 255.0);
                    }
                }
                e.cgl.rebind_framebuffer();
            }
            self.pending = Some(px);
        }
        e.trigger(self.trigger);
    }
    fn before_frame(&mut self, e: &mut Engine, _now: f64) {
        if let Some(px) = self.pending.take() {
            for k in 0..4 {
                e.set_num(self.out[k], px[k]);
            }
        }
    }
}
