//! Mixer: blends rendered pictures (cross-dissolve / Überblendung), scales them up and dims them; the switcher
//! mixes its program with it (AUTO: a cross-dissolve, `weighted_sum`).
//!
//! Each picture is a texture (a `RenderTarget`); the mixer stacks them on the output framebuffer, each with an opacity:
//!   out = layer0 * (1 - o1) + layer1 * o1          (cross-dissolve from layer 0 to layer 1)
//! More transition shaders (wipe, additive, luma key) can be added as compositor modes.

use crate::gl::{self, Gl, GLuint};
use std::ffi::CString;

/// An offscreen colour texture + depth buffer that a patch renders into.
pub struct RenderTarget {
    pub fbo: GLuint,
    pub texture: GLuint,
    depth: GLuint,
}

impl RenderTarget {
    pub fn new(g: &Gl, width: i32, height: i32) -> Result<RenderTarget, String> {
        unsafe {
            let (mut fbo, mut tex, mut depth) = (0, 0, 0);
            (g.GenTextures)(1, &mut tex);
            (g.BindTexture)(gl::TEXTURE_2D, tex);
            (g.TexImage2D)(gl::TEXTURE_2D, 0, gl::RGBA8 as i32, width, height, 0, gl::RGBA, gl::UNSIGNED_BYTE, std::ptr::null());
            for (p, v) in [(gl::TEXTURE_MIN_FILTER, gl::NEAREST), (gl::TEXTURE_MAG_FILTER, gl::NEAREST), (gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE), (gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE)] {
                (g.TexParameteri)(gl::TEXTURE_2D, p, v);
            }
            (g.GenFramebuffers)(1, &mut fbo);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
            (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, tex, 0);
            (g.GenRenderbuffers)(1, &mut depth);
            (g.BindRenderbuffer)(gl::RENDERBUFFER, depth);
            (g.RenderbufferStorage)(gl::RENDERBUFFER, gl::DEPTH24_STENCIL8, width, height);
            (g.FramebufferRenderbuffer)(gl::FRAMEBUFFER, gl::DEPTH_STENCIL_ATTACHMENT, gl::RENDERBUFFER, depth);
            if (g.CheckFramebufferStatus)(gl::FRAMEBUFFER) != gl::FRAMEBUFFER_COMPLETE {
                return Err("layer framebuffer incomplete".into());
            }
            Ok(RenderTarget { fbo, texture: tex, depth })
        }
    }

    pub fn delete(&self, g: &Gl) {
        unsafe {
            (g.DeleteFramebuffers)(1, &self.fbo);
            (g.DeleteTextures)(1, &self.texture);
            (g.DeleteRenderbuffers)(1, &self.depth);
        }
    }
}

/// How the opacity of the incoming layer follows the fade progress.
#[derive(Clone, Copy)]
pub enum Curve {
    Linear,
    Smooth,
}

impl Curve {
    pub fn apply(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Curve::Linear => t,
            Curve::Smooth => t * t * (3.0 - 2.0 * t),
        }
    }
}

pub struct Mixer {
    vao: GLuint,
    /// add_weighted: rgba * weight, added (blend ONE, ONE)
    weighted: GLuint,
    loc_wtex: i32,
    loc_weight: i32,
    up: GLuint,
    loc_utex: i32,
    loc_dither: i32,
    loc_seed: i32,
}

const VERT: &str = "#version 300 es
out vec2 uv;
void main() {
    // one triangle that covers the screen, no vertex buffer needed
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    uv = p;
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}";

const FRAG_WEIGHTED: &str = "#version 300 es
precision highp float;
uniform sampler2D tex;
uniform float weight;
in vec2 uv;
out vec4 outColor;
void main() {
    outColor = texture(tex, uv) * weight;
}";

/// A smaller render scaled up (bilinear), optionally with a fine noise (triangular, about ±1.5 of 255) so that soft
/// gradients show no steps; scaled by alpha, so premultiplied colour stays within its alpha (keys stay clean).
const FRAG_UP: &str = "#version 300 es
precision highp float;
uniform sampler2D tex;
uniform float dither;
uniform float seed;
in vec2 uv;
out vec4 outColor;
float hash(vec2 p) {
    p = fract(p * vec2(443.897, 441.423) + seed);
    p += dot(p, p.yx + 19.19);
    return fract((p.x + p.y) * p.x);
}
void main() {
    vec4 c = texture(tex, uv);
    float n = hash(gl_FragCoord.xy) + hash(gl_FragCoord.yx + 7.13) - 1.0;
    c.rgb = clamp(c.rgb + n * dither * 1.5 / 255.0 * c.a, 0.0, 1.0);
    outColor = c;
}";

impl Mixer {
    pub fn new(g: &Gl) -> Result<Mixer, String> {
        unsafe {
            let link = |frag: &str| g.program(VERT, frag).map_err(|e| format!("mixer shader: {}", e));
            let w = link(FRAG_WEIGHTED)?;
            let u = link(FRAG_UP)?;
            let mut vao = 0;
            (g.GenVertexArrays)(1, &mut vao);
            let loc = |p: GLuint, n: &str| (g.GetUniformLocation)(p, CString::new(n).unwrap().as_ptr());
            Ok(Mixer {
                vao,
                weighted: w,
                loc_wtex: loc(w, "tex"),
                loc_weight: loc(w, "weight"),
                up: u,
                loc_utex: loc(u, "tex"),
                loc_dither: loc(u, "dither"),
                loc_seed: loc(u, "seed"),
            })
        }
    }

    /// Deletes its programs and vertex array (the render targets it mixes are their owners').
    pub fn delete(&self, g: &Gl) {
        unsafe {
            (g.DeleteProgram)(self.weighted);
            (g.DeleteProgram)(self.up);
            (g.DeleteVertexArrays)(1, &self.vao);
        }
    }

    /// Draws `tex` (a smaller render) over all of `fbo`, scaled up bilinearly; `dither`: with a fine noise, new
    /// every frame (`seed`).
    pub fn upscale(&self, g: &Gl, fbo: GLuint, width: i32, height: i32, tex: GLuint, dither: bool, seed: f32) {
        unsafe {
            (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
            (g.Viewport)(0, 0, width, height);
            (g.Disable)(gl::DEPTH_TEST);
            (g.Disable)(gl::CULL_FACE);
            (g.Disable)(gl::SCISSOR_TEST);
            (g.Disable)(gl::BLEND);
            (g.ColorMask)(1, 1, 1, 1);
            (g.UseProgram)(self.up);
            (g.BindVertexArray)(self.vao);
            (g.ActiveTexture)(gl::TEXTURE0);
            (g.BindTexture)(gl::TEXTURE_2D, tex);
            (g.TexParameteri)(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::LINEAR);
            (g.TexParameteri)(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::LINEAR);
            (g.Uniform1i)(self.loc_utex, 0);
            (g.Uniform1f)(self.loc_dither, if dither { 1.0 } else { 0.0 });
            (g.Uniform1f)(self.loc_seed, seed.fract());
            (g.DrawArrays)(gl::TRIANGLES, 0, 3);
            (g.BindVertexArray)(0);
        }
    }

    /// Clears `fbo` to transparent black, then adds each texture * weight (all four channels, so alpha
    /// dissolves too: a fill + key output keys the mix).
    pub fn weighted_sum(&self, g: &Gl, fbo: GLuint, width: i32, height: i32, layers: &[(GLuint, f32)]) {
        unsafe {
            (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
            (g.Viewport)(0, 0, width, height);
            (g.Disable)(gl::DEPTH_TEST);
            (g.Disable)(gl::CULL_FACE);
            (g.Disable)(gl::SCISSOR_TEST);
            (g.ColorMask)(1, 1, 1, 1);
            (g.ClearColor)(0.0, 0.0, 0.0, 0.0);
            (g.Clear)(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT);
            (g.Enable)(gl::BLEND);
            (g.BlendEquationSeparate)(gl::FUNC_ADD, gl::FUNC_ADD);
            (g.BlendFuncSeparate)(gl::ONE, gl::ONE, gl::ONE, gl::ONE);
            (g.UseProgram)(self.weighted);
            (g.BindVertexArray)(self.vao);
            (g.ActiveTexture)(gl::TEXTURE0);
            (g.Uniform1i)(self.loc_wtex, 0);
            for &(tex, w) in layers {
                if w <= 0.0 {
                    continue;
                }
                (g.BindTexture)(gl::TEXTURE_2D, tex);
                (g.Uniform1f)(self.loc_weight, w);
                (g.DrawArrays)(gl::TRIANGLES, 0, 3);
            }
            (g.BindVertexArray)(0);
            (g.Disable)(gl::BLEND);
        }
    }

    /// Lays each texture * weight over what `fbo` holds (premultiplied alpha: dst * (1 - alpha) + src), alpha
    /// included, so a key over a fill + key output stays keyed. The switcher's downstream keys.
    pub fn over(&self, g: &Gl, fbo: GLuint, width: i32, height: i32, layers: &[(GLuint, f32)]) {
        unsafe {
            (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
            (g.Viewport)(0, 0, width, height);
            (g.Disable)(gl::DEPTH_TEST);
            (g.Disable)(gl::CULL_FACE);
            (g.Disable)(gl::SCISSOR_TEST);
            (g.ColorMask)(1, 1, 1, 1);
            (g.Enable)(gl::BLEND);
            (g.BlendEquationSeparate)(gl::FUNC_ADD, gl::FUNC_ADD);
            (g.BlendFuncSeparate)(gl::ONE, gl::ONE_MINUS_SRC_ALPHA, gl::ONE, gl::ONE_MINUS_SRC_ALPHA);
            (g.UseProgram)(self.weighted);
            (g.BindVertexArray)(self.vao);
            (g.ActiveTexture)(gl::TEXTURE0);
            (g.Uniform1i)(self.loc_wtex, 0);
            for &(tex, w) in layers {
                if w <= 0.0 {
                    continue;
                }
                (g.BindTexture)(gl::TEXTURE_2D, tex);
                (g.Uniform1f)(self.loc_weight, w);
                (g.DrawArrays)(gl::TRIANGLES, 0, 3);
            }
            (g.BindVertexArray)(0);
            (g.Disable)(gl::BLEND);
        }
    }

    /// Multiplies the colour in `fbo` by `factor`, alpha unchanged: a brightness (premultiplied colour gets
    /// darker, a key keeps its shape). One blend pass, no texture read.
    pub fn dim(&self, g: &Gl, fbo: GLuint, width: i32, height: i32, factor: f32) {
        unsafe {
            (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
            (g.Viewport)(0, 0, width, height);
            (g.Disable)(gl::DEPTH_TEST);
            (g.Disable)(gl::CULL_FACE);
            (g.Disable)(gl::SCISSOR_TEST);
            (g.ColorMask)(1, 1, 1, 1);
            (g.Enable)(gl::BLEND);
            (g.BlendEquationSeparate)(gl::FUNC_ADD, gl::FUNC_ADD);
            // dst = src * 0 + dst * (factor, factor, factor) for colour, dst * 1 for alpha
            (g.BlendFuncSeparate)(gl::ZERO, gl::CONSTANT_COLOR, gl::ZERO, gl::ONE);
            (g.BlendColor)(factor, factor, factor, 1.0);
            (g.UseProgram)(self.weighted);
            (g.BindVertexArray)(self.vao);
            (g.Uniform1f)(self.loc_weight, 0.0);
            (g.DrawArrays)(gl::TRIANGLES, 0, 3);
            (g.BindVertexArray)(0);
            (g.BlendColor)(0.0, 0.0, 0.0, 0.0);
            (g.Disable)(gl::BLEND);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gl::Headless;

    /// dim: colour times the factor, alpha as it was (a key keeps its shape).
    #[test]
    fn dim_darkens_colour_not_alpha() {
        let _l = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let h = Headless::new(8, 8).unwrap();
        let g = &h.gl;
        let m = Mixer::new(g).unwrap();
        let t = RenderTarget::new(g, 8, 8).unwrap();
        unsafe {
            (g.BindFramebuffer)(gl::FRAMEBUFFER, t.fbo);
            (g.Viewport)(0, 0, 8, 8);
            (g.ClearColor)(0.8, 0.4, 0.2, 0.8);
            (g.Clear)(gl::COLOR_BUFFER_BIT);
        }
        m.dim(g, t.fbo, 8, 8, 0.5);
        let px = h.read_rgba_from(t.fbo);
        let want = [102.0, 51.0, 25.5, 204.0];
        for p in px.chunks(4) {
            for c in 0..4 {
                assert!((p[c] as f64 - want[c]).abs() <= 1.5, "{:?}", &px[..4]);
            }
        }
        t.delete(g);
    }

    /// Fills `t` with `a` on its left half and `b` on its right half.
    fn fill_halves(g: &Gl, t: &RenderTarget, w: i32, h: i32, a: [f32; 4], b: [f32; 4]) {
        unsafe {
            (g.BindFramebuffer)(gl::FRAMEBUFFER, t.fbo);
            (g.Viewport)(0, 0, w, h);
            (g.Enable)(gl::SCISSOR_TEST);
            for (x, c) in [(0, a), (w / 2, b)] {
                (g.Scissor)(x, 0, w / 2, h);
                (g.ClearColor)(c[0], c[1], c[2], c[3]);
                (g.Clear)(gl::COLOR_BUFFER_BIT);
            }
            (g.Disable)(gl::SCISSOR_TEST);
        }
    }

    /// The switcher's AUTO (cross-dissolve): weighted_sum of A * (1 - t) and B * t is, per pixel and channel
    /// (alpha included), A·(1−t) + B·t.
    #[test]
    fn cross_dissolve_is_a_times_one_minus_t_plus_b_times_t() {
        let _l = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (w, h) = (8, 4);
        let ctx = Headless::new(w, h).unwrap();
        let g = &ctx.gl;
        let m = Mixer::new(g).unwrap();
        let (a, b, out) = (RenderTarget::new(g, w, h).unwrap(), RenderTarget::new(g, w, h).unwrap(), RenderTarget::new(g, w, h).unwrap());
        fill_halves(g, &a, w, h, [0.8, 0.2, 0.4, 1.0], [1.0, 1.0, 1.0, 1.0]);
        fill_halves(g, &b, w, h, [0.0, 0.6, 1.0, 1.0], [0.1, 0.2, 0.3, 0.5]);
        let (pa, pb) = (ctx.read_rgba_from(a.fbo), ctx.read_rgba_from(b.fbo));
        for t in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
            m.weighted_sum(g, out.fbo, w, h, &[(a.texture, 1.0 - t), (b.texture, t)]);
            let px = ctx.read_rgba_from(out.fbo);
            for i in 0..px.len() {
                let want = pa[i] as f32 * (1.0 - t) + pb[i] as f32 * t;
                assert!((px[i] as f32 - want).abs() <= 1.0, "t {}: byte {} is {}, want {} (A {}, B {})", t, i, px[i], want, pa[i], pb[i]);
            }
        }
        for t in [a, b, out] {
            t.delete(g);
        }
        m.delete(g);
    }
}
