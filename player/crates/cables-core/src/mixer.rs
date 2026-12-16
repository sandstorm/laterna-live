//! Mixer: runs several patches at once and blends them (cross-dissolve / Überblendung).
//!
//! Each layer is a full patch engine rendering into its own offscreen texture. The compositor
//! then stacks the layer textures on the output framebuffer, each with an opacity:
//!   out = layer0 * (1 - o1) + layer1 * o1          (cross-dissolve from layer 0 to layer 1)
//! More transition shaders (wipe, additive, luma key) can be added as compositor modes.

use crate::engine::Engine;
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

pub struct Layer {
    pub engine: Engine,
    pub target: RenderTarget,
    /// Patch-clock frame counter of this layer (its own time starts when it first renders).
    pub frames: u64,
    /// its weight in the mix (0: hidden and paused)
    pub opacity: f32,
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
    pub layers: Vec<Layer>,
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
                layers: vec![],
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

    /// Deletes its programs and vertex array (its layers free theirs when they are dropped).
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

    pub fn add_layer(&mut self, mut engine: Engine, width: i32, height: i32) -> Result<usize, String> {
        let target = RenderTarget::new(&engine.cgl.gl, width, height)?;
        engine.cgl.target_fbo = target.fbo;
        self.layers.push(Layer { engine, target, frames: 0, opacity: 0.0 });
        Ok(self.layers.len() - 1)
    }

    /// Renders every visible layer one frame further, then mixes them into `out_fbo` as the switcher mixes its
    /// program (`weighted_sum`: each layer * its opacity, alpha included).
    pub fn frame(&mut self, g: &Gl, clock_base: f64, fps: f64, out_fbo: GLuint, width: i32, height: i32) {
        for layer in &mut self.layers {
            if layer.opacity <= 0.0 {
                continue; // hidden layers are paused (and keep their place in time)
            }
            layer.frames += 1;
            layer.engine.frame(clock_base + layer.frames as f64 / fps);
        }
        let weights: Vec<(GLuint, f32)> = self.layers.iter().map(|l| (l.target.texture, l.opacity)).collect();
        self.weighted_sum(g, out_fbo, width, height, &weights);
    }
}

/// A scheduled cross-dissolve from `from` to `to`, in output-clock seconds.
pub struct Crossfade {
    pub from: usize,
    pub to: usize,
    pub start: f64,
    pub duration: f64,
    pub curve: Curve,
}

impl Crossfade {
    /// Sets the layers' weights for output time `t` (seconds since the mix started): `from` * (1 - p) + `to` * p,
    /// as the switcher's AUTO.
    pub fn apply(&self, mixer: &mut Mixer, t: f64) {
        let p = if self.duration <= 0.0 { if t >= self.start { 1.0 } else { 0.0 } } else { (t - self.start) / self.duration };
        let o = self.curve.apply(p) as f32;
        mixer.layers[self.from].opacity = 1.0 - o;
        mixer.layers[self.to].opacity = o;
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
}
