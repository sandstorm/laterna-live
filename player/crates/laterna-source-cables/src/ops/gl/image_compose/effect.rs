//! The shader-only texture effect (`Spec`, `Effect`) most ImageCompose ops are made of.

use crate::cgl::{Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::texture::Texture;
use std::collections::HashMap;

// ---------------------------------------------------------------------------------------------
// Generic texture effect

/// Port declarations, in the JavaScript op's order.
pub enum P {
    Trigger(&'static str),
    OutTrigger(&'static str),
    Float(&'static str, f64),
    /// inFloatSlider(name, Math.random())
    Random(&'static str),
    Bool(&'static str, bool),
    Str(&'static str, &'static str),
    Texture(&'static str),
    /// CGL.TextureEffect.AddBlendSelect
    Blend(&'static str),
    /// CGL.TextureEffect.AddBlendAlphaMask ("Alpha Mask", Off/On)
    AlphaMask,
}

/// Uniforms. Values are read from ports on every pass.
pub enum U {
    F(&'static str, &'static str),
    F3(&'static str, [&'static str; 3]),
    Bool(&'static str, &'static str),
    Tex(&'static str, i32),
    /// set by the spec's `pre` function
    Computed(&'static str),
}

/// `Spec::textures` port name that binds the effect's current source texture to a slot
/// (for ops that put the source on a unit other than 0).
pub const SRC: &str = "#src";

pub struct Spec {
    pub name: &'static str,
    pub frag: &'static str,
    pub ports: &'static [P],
    pub uniforms: &'static [U],
    /// extra texture inputs: (slot, port)
    pub textures: &'static [(u32, &'static str)],
    /// (blend select port, amount port, has alpha mask port)
    pub blend: Option<(&'static str, &'static str, bool)>,
    /// defines derived from ports, applied before each pass
    pub defines: fn(&Ctx, &mut Shader),
    /// computed uniforms; return false to skip the pass (the trigger still fires)
    pub pre: fn(&Ctx, &mut Shader) -> bool,
}

pub struct Ctx<'a> {
    pub e: &'a Engine,
    pub ports: &'a HashMap<&'static str, PortId>,
    pub src: &'a Texture,
    pub aspect: f32,
}

impl Ctx<'_> {
    pub fn num(&self, name: &str) -> f64 {
        self.e.num(self.ports[name])
    }
    pub fn bool(&self, name: &str) -> bool {
        self.e.bool(self.ports[name])
    }
    pub fn str(&self, name: &str) -> String {
        self.e.get(self.ports[name]).as_str()
    }
    pub fn linked(&self, name: &str) -> bool {
        self.e.is_linked(self.ports[name])
    }
    /// port.get() of a texture port is truthy
    pub fn texture(&self, name: &str) -> bool {
        self.e.texture(self.ports[name]).is_some()
    }
}

pub struct Effect {
    pub(crate) spec: &'static Spec,
    pub(crate) ports: HashMap<&'static str, PortId>,
    pub(crate) next: PortId,
    pub(crate) shader: ShaderId,
}

impl Effect {
    pub fn port(&self, name: &str) -> PortId {
        self.ports[name]
    }
}

pub fn effect(b: &mut Builder, spec: &'static Spec) -> Box<dyn Op> {
    Box::new(new_effect(b, spec))
}

pub fn new_effect(b: &mut Builder, spec: &'static Spec) -> Effect {
    let mut ports = HashMap::new();
    let mut next = 0;
    for p in spec.ports {
        match p {
            P::Trigger(n) => { ports.insert(*n, b.in_trigger(n)); }
            P::OutTrigger(n) => { next = b.out_trigger(n); ports.insert(*n, next); }
            P::Float(n, d) => { ports.insert(*n, b.in_float(n, *d)); }
            P::Random(n) => { let r = b.random(); ports.insert(*n, b.in_float(n, r)); }
            P::Bool(n, d) => { ports.insert(*n, b.in_bool(n, *d)); }
            P::Str(n, d) => { ports.insert(*n, b.in_string(n, d)); }
            P::Texture(n) => { ports.insert(*n, b.in_texture(n)); }
            P::Blend(n) => { ports.insert(*n, b.in_string(n, "normal")); }
            P::AlphaMask => { ports.insert("Alpha Mask", b.in_string("Alpha Mask", "Off")); }
        }
    }
    let mut s = Shader::new(spec.name, DEFAULT_VERT, spec.frag);
    // effect ops create plain `new CGL.Uniform(shader, ...)`: the fragment source declares them
    let st = Stage::Undeclared;
    for u in spec.uniforms {
        match u {
            U::F(name, _) | U::Computed(name) => s.add_uniform(st, name, UniformValue::F1(0.0)),
            U::F3(name, _) => s.add_uniform(st, name, UniformValue::F3([0.0; 3])),
            U::Bool(name, _) => s.add_uniform(st, name, UniformValue::Bool(false)),
            U::Tex(name, slot) => s.add_uniform(st, name, UniformValue::Tex(*slot)),
        }
    }
    if spec.frag.contains("{{CGL.RANDOM_TEX}}") {
        s.add_uniform(st, "CGLRNDTEX", UniformValue::Tex(7)); // the lib's initUniforms
    }
    let shader = b.e.cgl.add_shader(s);
    Effect { spec, ports, next, shader }
}

/// TextureEffect.onChangeBlendSelect
pub fn blend_defines(s: &mut Shader, mode: &str, mask_alpha: bool) {
    for (def, name) in [
        ("BM_NORMAL", "normal"), ("BM_MULTIPLY", "multiply"), ("BM_MULTIPLY_INV", "multiply invert"), ("BM_AVERAGE", "average"),
        ("BM_ADD", "add"), ("BM_SUBTRACT_ONE", "subtract one"), ("BM_SUBTRACT", "subtract"), ("BM_DIFFERENCE", "difference"),
        ("BM_NEGATION", "negation"), ("BM_EXCLUSION", "exclusion"), ("BM_LIGHTEN", "lighten"), ("BM_DARKEN", "darken"),
        ("BM_OVERLAY", "overlay"), ("BM_SCREEN", "screen"), ("BM_SOFTLIGHT", "softlight"), ("BM_HARDLIGHT", "hardlight"),
        ("BM_COLORDODGE", "color dodge"), ("BM_COLORBURN", "color burn"), ("BM_MATH_ADD", "Math Add"), ("BM_MATH_SUB", "Math Subtract"),
        ("BM_MATH_MUL", "Math Multiply"), ("BM_MATH_DIV", "Math Divide"),
    ] {
        s.toggle_define(def, mode == name);
    }
    s.toggle_define("BM_MATH", mode.starts_with("Math "));
    s.toggle_define("BM_ALPHAMASKED", mask_alpha);
}

impl Op for Effect {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        // checkOpInEffect: outside an ImageCompose the op does nothing (and does not trigger on)
        let Some(fx) = e.cgl.current_effect.clone() else { return };
        let (src, aspect) = {
            let f = fx.borrow();
            (f.current_source(), f.aspect_ratio)
        };
        let shader_id = self.shader;
        let mut shader = std::mem::replace(&mut e.cgl.shaders[shader_id], Shader::new("", "", ""));
        let run = {
            let ctx = Ctx { e, ports: &self.ports, src: &src, aspect };
            for u in self.spec.uniforms {
                match u {
                    U::F(name, port) => shader.set_uniform(name, UniformValue::F1(ctx.num(port) as f32)),
                    U::F3(name, ps) => shader.set_uniform(name, UniformValue::F3(ps.map(|p| ctx.num(p) as f32))),
                    U::Bool(name, port) => shader.set_uniform(name, UniformValue::Bool(ctx.bool(port))),
                    U::Tex(..) | U::Computed(_) => {}
                }
            }
            if let Some((mode, _, mask)) = self.spec.blend {
                let masked = mask && ctx.str("Alpha Mask") == "On";
                blend_defines(&mut shader, &ctx.str(mode), masked);
            }
            (self.spec.defines)(&ctx, &mut shader);
            (self.spec.pre)(&ctx, &mut shader)
        };
        e.cgl.shaders[shader_id] = shader;
        if run {
            e.cgl.push_shader(shader_id);
            e.cgl.effect_bind();
            e.cgl.set_texture(0, src.tex);
            for (slot, port) in self.spec.textures {
                if *port == SRC {
                    e.cgl.set_texture(*slot, src.tex);
                } else if let Some(t) = e.texture(self.ports[port]) {
                    e.cgl.set_texture(*slot, t.tex);
                }
            }
            if self.spec.frag.contains("{{CGL.RANDOM_TEX}}") {
                let t = e.random_texture(); // the lib's onBind
                e.cgl.set_texture(7, t.tex);
            }
            e.cgl.effect_finish();
            e.cgl.pop_shader();
        }
        e.trigger(self.next);
    }
}

/// Passes of a blur: each reaches further (1 + i * i pixels), so more than this only cost time.
pub const MAX_PASSES: f64 = 1000.0;

// ---------------------------------------------------------------------------------------------
// imagecompose2: DrawImage_v3, Clarity, Fog_v4, ChromaticAberration_v2, Noise.GlitchNoise_v2,
// PixelDisplacement_v3, ScrollTexture, ImageComposeSnapshot

/// An effect whose shader uses the op's own vertex shader instead of the default one.
pub(crate) fn new_effect_with_vert(b: &mut Builder, spec: &'static Spec, vert: &str) -> Effect {
    let fx = new_effect(b, spec);
    let old = std::mem::replace(&mut b.e.cgl.shaders[fx.shader], Shader::new("", "", ""));
    let mut s = Shader::new(spec.name, vert, spec.frag);
    s.uniforms = old.uniforms;
    b.e.cgl.shaders[fx.shader] = s;
    fx
}

pub(crate) fn no_defines(_: &Ctx, _: &mut Shader) {}

pub(crate) fn no_pre(_: &Ctx, _: &mut Shader) -> bool {
    true
}

pub(crate) const DEFAULT_VERT: &str = shader!("default.vert");
