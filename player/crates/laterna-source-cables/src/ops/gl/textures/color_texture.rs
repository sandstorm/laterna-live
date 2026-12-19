//! Ops.Gl.Textures.ColorTexture and NoiseTexture.

use crate::engine::{Builder, Engine, Op, OpId, PortId};
use crate::ops::Registry;
use crate::ops::gl::framebuffer::Framebuffer2;
use crate::ops::gl::textures::texture::{flip_rows, to_u8};
use crate::texture::{Filter, PixelFormat, Texture, Wrap};
use laterna_base_gl as gl;
use std::ffi::c_void;

// =============================================================================================
// Ops.Gl.Textures.ColorTexture

struct ColorTexture {
    op: OpId,
    rgba: [PortId; 4],
    out: PortId,
    fb: Option<Framebuffer2>,
    was_fp: bool,
}

pub fn color_texture(b: &mut Builder) -> Box<dyn Op> {
    let mut rgba = [0; 4];
    for (i, name) in ["r", "g", "b"].iter().enumerate() {
        let v = b.random();
        rgba[i] = b.in_float(name, v);
    }
    rgba[3] = b.in_float("a", 1.0);
    let out = b.out_texture("texture_out");
    b.e.add_next_frame_once(b.op);
    Box::new(ColorTexture { op: b.op, rgba, out, fb: None, was_fp: false })
}

impl Op for ColorTexture {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        e.add_next_frame_once(self.op);
    }
    fn frame_once(&mut self, e: &mut Engine) {
        let [r, g, b, a] = self.rgba.map(|p| e.num(p));
        let out_of_range = |x: f64| !(0.0..=1.0).contains(&x);
        let fp = self.was_fp || out_of_range(r) || out_of_range(g) || out_of_range(b);
        if self.fb.is_none() || self.was_fp != fp {
            let format = if fp { PixelFormat::Rgba32F } else { PixelFormat::Rgba8 };
            self.fb = Some(Framebuffer2::new(&e.cgl.gl, 8, 8, format, 0, Filter::Linear, Wrap::Repeat, false, true));
            self.was_fp = fp;
        }
        let fb = self.fb.as_ref().unwrap();
        fb.render_start(e);
        e.cgl.clear(r as f32, g as f32, b as f32, a as f32, false);
        fb.render_end(e);
        let tex = fb.color.clone();
        e.set_texture(self.out, Some(tex));
    }
}

// =============================================================================================
// Ops.Gl.Textures.NoiseTexture

struct NoiseTexture {
    op: OpId,
    size: [PortId; 2],
    filter: PortId,
    wrap: PortId,
    color: PortId,
    pixel: PortId,
    integer: PortId,
    seed: PortId,
    /// per channel: (out, min, max)
    channels: [(PortId, PortId, PortId); 4],
    out: PortId,
    num_pixel: PortId,
}

pub fn noise_texture(b: &mut Builder) -> Box<dyn Op> {
    let size = [b.in_float("Width", 256.0), b.in_float("Height", 256.0)];
    let filter = b.in_string("Filter", "nearest");
    let wrap = b.in_string("Wrap", "repeat");
    let color = b.in_bool("Color", false);
    let pixel = b.in_string("Pixel Format", "RGBA 8bit ubyte");
    let integer = b.in_bool("Integer", false);
    let seed = b.in_float("Seed", 1.0);
    let mut channels = [(0, 0, 0); 4];
    for (i, (c, min)) in [("R", 0.0), ("G", 0.0), ("B", 0.0), ("A", 1.0)].iter().enumerate() {
        channels[i] = (b.in_bool(&format!("Channel {}", c), true), b.in_float(&format!("Min {}", c), *min), b.in_float(&format!("Max {}", c), 1.0));
    }
    let out = b.out_texture("Texture");
    let num_pixel = b.out_number("Total Pixel");
    b.e.add_next_frame_once(b.op);
    Box::new(NoiseTexture { op: b.op, size, filter, wrap, color, pixel, integer, seed, channels, out, num_pixel })
}

impl Op for NoiseTexture {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        e.add_next_frame_once(self.op);
    }
    fn frame_once(&mut self, e: &mut Engine) {
        let is_fp = e.get(self.pixel).as_str().contains("float");
        let max = e.cgl.max_tex_size as f64;
        let w = (e.limit("RandomTexture width", e.num(self.size[0]).ceil(), max) as i64).max(1) as usize;
        let h = (e.limit("RandomTexture height", e.num(self.size[1]).ceil(), max) as i64).max(1) as usize;
        let num = w * 4 * h;
        let ch = self.channels.map(|(o, min, max)| (e.bool(o), e.num(min), e.num(max) - e.num(min)));
        e.random_seed = e.num(self.seed);
        let color = e.bool(self.color);
        // values as JavaScript computes them (f64), stored per format below
        let mut px = vec![0f64; num];
        let rnd = |c: usize, e: &mut Engine| ch[c].1 + e.seeded_random() * ch[c].2;
        for i in (0..num).step_by(4) {
            if color {
                for c in 0..4 {
                    px[i + c] = rnd(c, e);
                }
            } else {
                let c = rnd(0, e);
                px[i..i + 3].fill(c);
                px[i + 3] = if is_fp { 1.0 } else { 255.0 };
            }
        }
        let (filter, wrap) = (
            if e.get(self.filter).as_str() == "linear" { Filter::Linear } else { Filter::Nearest },
            match e.get(self.wrap).as_str().as_str() { "mirrored repeat" => Wrap::MirroredRepeat, "clamp to edge" => Wrap::ClampToEdge, _ => Wrap::Repeat },
        );
        let integer = e.bool(self.integer);
        let g = e.cgl.gl;
        let tex = if is_fp {
            let mut data: Vec<f32> = px.iter().map(|&v| v as f32).collect();
            if integer {
                // Math.round(x - 0.5), read back from and stored into the Float32Array
                data.iter_mut().for_each(|v| *v = ((*v as f64 - 0.5) + 0.5).floor() as f32);
            }
            for (c, (on, _, _)) in ch.iter().enumerate() {
                if !on {
                    data.iter_mut().skip(c).step_by(4).for_each(|v| *v = 0.0);
                }
            }
            let data = flip_rows(&data, w * 4);
            let t = Texture::new(&g, w as i32, h as i32, filter, wrap, PixelFormat::Rgba32F, None);
            unsafe {
                (g.BindTexture)(gl::TEXTURE_2D, t.tex);
                (g.PixelStorei)(gl::UNPACK_ALIGNMENT, 1);
                (g.TexSubImage2D)(gl::TEXTURE_2D, 0, 0, 0, w as i32, h as i32, gl::RGBA, gl::FLOAT, data.as_ptr() as *const c_void);
                (g.BindTexture)(gl::TEXTURE_2D, 0);
            }
            t
        } else {
            // (Integer: Math.round(x - 0.5) of the whole numbers a Uint8Array holds is a no-op)
            let mut data: Vec<u8> = px.iter().enumerate().map(|(i, &v)| if !color && i % 4 == 3 { 255 } else { to_u8(v * 255.0) }).collect();
            for (c, (on, _, _)) in ch.iter().enumerate() {
                if !on {
                    data.iter_mut().skip(c).step_by(4).for_each(|v| *v = 0);
                }
            }
            Texture::new(&g, w as i32, h as i32, filter, wrap, PixelFormat::Rgba8, Some(&flip_rows(&data, w * 4)))
        };
        e.cgl.state.vao = 0;
        e.set_num(self.num_pixel, (w * h) as f64);
        e.set_texture(self.out, Some(tex));
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.Textures.ColorTexture", color_texture);
    r.insert("Ops.Gl.Textures.NoiseTexture", noise_texture);
}
