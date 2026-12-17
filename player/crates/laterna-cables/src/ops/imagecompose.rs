//! Image composition: Ops.Gl.ImageCompose.ImageCompose_v4, the texture-effect ops that run
//! inside it, and Ops.Gl.Meshes.FullscreenRectangle_v2 to show a texture.
//!
//! Most effect ops share one shape (cgl_textureeffect.js): a full-screen pass with the op's
//! fragment shader, uniforms fed from ports, optional blend modes. They are described as data
//! (`Spec`) and run by `Effect`; each spec lists ports in the same order as the JavaScript op,
//! which keeps Math.random() defaults in step.

use crate::cgl::{Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::glm;
use crate::texture::{Filter, PixelFormat, Texture, TextureEffect, Wrap};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

const DEFAULT_VERT: &str = include_str!("../../shaders/default.vert");

macro_rules! frag {
    ($op:literal, $file:literal) => {
        include_str!(concat!("../../shaders/ops/", $op, "/", $file))
    };
}

// ---------------------------------------------------------------------------------------------
// Ops.Gl.ImageCompose.ImageCompose_v4

struct ImageComposeV4 {
    in_tex: PortId,
    uv_tex: PortId,
    size: PortId,
    width: PortId,
    height: PortId,
    filter: PortId,
    wrap: PortId,
    format: PortId,
    /// None for v3 (no Clear port: always clears)
    clear: Option<PortId>,
    /// v3: "Auto" without an input texture follows the viewport (v4: the canvas)
    v3: bool,
    rgba: [PortId; 4],
    next: PortId,
    tex_out: PortId,
    out_ratio: PortId,
    out_w: PortId,
    out_h: PortId,
    effect: Option<Rc<RefCell<TextureEffect>>>,
    tex: Option<Rc<Texture>>,
    copy_shader: Option<ShaderId>,
}

pub fn image_compose_v4(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let in_tex = b.in_texture("Base Texture");
    let uv_tex = b.in_texture("UV Texture");
    let size = b.in_string("Size", "Auto");
    let width = b.in_float("Width", 640.0);
    let height = b.in_float("Height", 480.0);
    let filter = b.in_string("Filter", "linear");
    let wrap = b.in_string("Wrap", "repeat");
    b.in_string("Anisotropic", "0");
    let format = b.in_string("Pixel Format", "RGBA 8bit ubyte");
    let clear = b.in_bool("Clear", true);
    let rgba = [b.in_float("R", 0.0), b.in_float("G", 0.0), b.in_float("B", 0.0), b.in_float("A", 0.0)];
    let next = b.out_trigger("Next");
    let tex_out = b.out_texture("texture_out");
    Box::new(ImageComposeV4 {
        in_tex, uv_tex, size, width, height, filter, wrap, format, clear: Some(clear), v3: false, rgba, next, tex_out,
        out_ratio: b.out_number("Aspect Ratio"),
        out_w: b.out_number("Texture Width"),
        out_h: b.out_number("Texture Height"),
        effect: None,
        tex: None,
        copy_shader: None,
    })
}

/// Ops.Gl.ImageCompose.ImageCompose_v3 (exports: Ops.Gl.TextureEffects.ImageCompose_v3): v4
/// without Anisotropic and Clear; "Auto" without an input texture uses the viewport size.
pub fn image_compose_v3(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let in_tex = b.in_texture("Base Texture");
    let uv_tex = b.in_texture("UV Texture");
    let size = b.in_string("Size", "Auto");
    let width = b.in_float("Width", 640.0);
    let height = b.in_float("Height", 480.0);
    let filter = b.in_string("Filter", "linear");
    let wrap = b.in_string("Wrap", "repeat");
    let format = b.in_string("Pixel Format", "RGBA 8bit ubyte");
    let rgba = [b.in_float("R", 0.0), b.in_float("G", 0.0), b.in_float("B", 0.0), b.in_float("A", 0.0)];
    let next = b.out_trigger("Next");
    let tex_out = b.out_texture("texture_out");
    Box::new(ImageComposeV4 {
        in_tex, uv_tex, size, width, height, filter, wrap, format, clear: None, v3: true, rgba, next, tex_out,
        out_ratio: b.out_number("Aspect Ratio"),
        out_w: b.out_number("Texture Width"),
        out_h: b.out_number("Texture Height"),
        effect: None,
        tex: None,
        copy_shader: None,
    })
}

fn filter_of(s: &str) -> Filter {
    match s { "nearest" => Filter::Nearest, "mipmap" => Filter::Mipmap, _ => Filter::Linear }
}
fn wrap_of(s: &str) -> Wrap {
    match s { "clamp to edge" => Wrap::ClampToEdge, "mirrored repeat" => Wrap::MirroredRepeat, _ => Wrap::Repeat }
}

impl ImageComposeV4 {
    fn size(&self, e: &Engine) -> (i32, i32) {
        let mode = e.get(self.size).as_str();
        let input = e.texture(self.in_tex);
        let (w, h) = match (mode.as_str(), &input) {
            ("Auto", Some(t)) => (t.width, t.height),
            ("Auto", None) if self.v3 => (e.cgl.viewport[2], e.cgl.viewport[3]),
            ("Auto", None) | ("Canvas", _) if !self.v3 => (e.cgl.width as i32, e.cgl.height as i32),
            _ => (e.num(self.width).ceil() as i32, e.num(self.height).ceil() as i32),
        };
        (w.max(1), h.max(1))
    }

    fn init(&mut self, e: &mut Engine) {
        let (w, h) = self.size(e);
        let tex = Texture::new(&e.cgl.gl, w, h, filter_of(&e.get(self.filter).as_str()), wrap_of(&e.get(self.wrap).as_str()), PixelFormat::from_str(&e.get(self.format).as_str()), None);
        let mut effect = TextureEffect::new(&e.cgl.gl);
        effect.set_source_texture(tex.clone());
        self.effect = Some(Rc::new(RefCell::new(effect)));
        self.tex = Some(tex);
        e.set_num(self.out_w, w as f64);
        e.set_num(self.out_h, h as f64);
        e.set_num(self.out_ratio, w as f64 / h as f64);
        let empty = e.cgl.empty_texture();
        e.set_texture(self.tex_out, Some(empty));
    }
}

impl Op for ImageComposeV4 {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if p == self.filter || p == self.wrap || p == self.format {
            self.effect = None; // reInitLater
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.effect.is_none() {
            self.init(e);
        }
        e.cgl.push_blend(false);
        // updateResolution
        let (w, h) = self.size(e);
        let t = self.tex.clone().unwrap();
        if t.width != w || t.height != h || t.filter != filter_of(&e.get(self.filter).as_str()) || t.wrap != wrap_of(&e.get(self.wrap).as_str()) {
            self.init(e);
        }
        let effect = self.effect.clone().unwrap();
        let old = e.cgl.current_effect.replace(effect.clone());
        let input = e.texture(self.in_tex);
        let bg = input.clone().unwrap_or_else(|| e.cgl.empty_texture());
        {
            let mut fx = effect.borrow_mut();
            fx.img_comp_ver = 3;
            fx.set_source_texture(self.tex.clone().unwrap());
            fx.start(Some(bg));
        }
        let target = effect.borrow().current_target();
        e.cgl.effect_begin(target.width, target.height);

        // copyTexture()
        if self.copy_shader.is_none() {
            let mut s = Shader::new("copytextureshader", DEFAULT_VERT, frag!("Ops.Gl.ImageCompose.ImageCompose_v4", "att_imgcomp.frag"));
            s.add_uniform(Stage::Frag, "tex", UniformValue::Tex(0));
            s.add_uniform(Stage::Frag, "UVTex", UniformValue::Tex(1));
            s.add_uniform(Stage::Frag, "bgColor", UniformValue::F4([0.0; 4]));
            self.copy_shader = Some(e.cgl.add_shader(s));
        }
        let cs = self.copy_shader.unwrap();
        let bg_color = self.rgba.map(|p| e.num(p) as f32);
        let no_clear = self.clear.is_some_and(|c| !e.bool(c));
        let use_tex = e.is_linked(self.in_tex) || no_clear;
        let use_uv = e.is_linked(self.uv_tex);
        {
            let s = &mut e.cgl.shaders[cs];
            s.set_uniform("bgColor", UniformValue::F4(bg_color));
            s.toggle_define("USE_TEX", use_tex);
            s.toggle_define("USE_UVTEX", use_uv);
        }
        let prev_out = e.texture(self.tex_out);
        let keep_previous = input.is_none() && no_clear && prev_out.is_some();
        if keep_previous {
            let tgt = effect.borrow().current_target();
            if Rc::ptr_eq(prev_out.as_ref().unwrap(), &tgt) {
                effect.borrow_mut().switched = true;
            }
        }
        e.cgl.push_shader(cs);
        e.cgl.effect_bind();
        if let Some(t) = &input {
            e.cgl.set_texture(0, t.tex);
        } else if keep_previous {
            e.cgl.set_texture(0, prev_out.as_ref().unwrap().tex);
        }
        if let Some(t) = e.texture(self.uv_tex) {
            e.cgl.set_texture(1, t.tex);
        }
        e.cgl.effect_finish();
        e.cgl.pop_shader();

        e.trigger(self.next);

        e.cgl.push_viewport(0, 0, e.num(self.width) as i32, e.num(self.height) as i32);
        e.cgl.effect_end();
        let result = effect.borrow().current_source();
        e.set_texture(self.tex_out, Some(result));
        e.cgl.pop_viewport();
        e.cgl.pop_blend();
        e.cgl.current_effect = old;
    }
}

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

fn no_defines(_: &Ctx, _: &mut Shader) {}
fn no_pre(_: &Ctx, _: &mut Shader) -> bool {
    true
}

pub struct Effect {
    spec: &'static Spec,
    ports: HashMap<&'static str, PortId>,
    next: PortId,
    shader: ShaderId,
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

// ---------------------------------------------------------------------------------------------
// Effect specs (ports / uniforms copied from the JavaScript ops)

pub static INVERT_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Invert_v2",
    frag: frag!("Ops.Gl.ImageCompose.Invert_v2", "att_invert.frag"),
    ports: &[P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Bool("Mask Invert", false), P::Texture("Mask"), P::Bool("Invert R", true), P::Bool("Invert G", true), P::Bool("Invert B", true), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "Amount"), U::Tex("texMask", 1)],
    textures: &[(1, "Mask")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        s.toggle_define("USE_MASK", c.linked("Mask"));
        s.toggle_define("MASK_INVERT", c.bool("Mask Invert"));
        s.define("INVR", if c.bool("Invert R") { "1.0" } else { "0.0" });
        s.define("INVG", if c.bool("Invert G") { "1.0" } else { "0.0" });
        s.define("INVB", if c.bool("Invert B") { "1.0" } else { "0.0" });
    },
    pre: no_pre,
};

pub static COLOR_V2: Spec = Spec {
    name: "textureeffect color",
    frag: frag!("Ops.Gl.ImageCompose.Color_v2", "att_color.frag"),
    ports: &[P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::AlphaMask, P::Texture("Mask"), P::Bool("Mask Invert", false), P::Random("r"), P::Random("g"), P::Random("b"), P::Float("A", 1.0), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::Tex("mask", 1), U::F("r", "r"), U::F("g", "g"), U::F("b", "b"), U::F("a", "A"), U::F("amount", "Amount")],
    textures: &[(1, "Mask")],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("MASK", c.linked("Mask"));
        s.toggle_define("INVERTMASK", c.bool("Mask Invert"));
    },
    pre: no_pre,
};

pub static BRIGHTNESS_CONTRAST: Spec = Spec {
    name: "brightnesscontrast",
    frag: frag!("Ops.Gl.ImageCompose.BrightnessContrast", "att_brightness_contrast.frag"),
    ports: &[P::Trigger("render"), P::Float("contrast", 0.5), P::Float("brightness", 0.5), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "contrast"), U::F("amountbright", "brightness")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};

pub static LEVELS_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Levels_v2",
    frag: frag!("Ops.Gl.ImageCompose.Levels_v2", "att_levels.frag"),
    ports: &[P::Trigger("Render"), P::Float("In Min", 0.0), P::Float("Midpoint", 0.5), P::Float("In Max", 1.0), P::Float("Out Min", 0.0), P::Float("Out Max", 1.0), P::OutTrigger("Next")],
    uniforms: &[U::F("inMin", "In Min"), U::F("midPoint", "Midpoint"), U::F("inMax", "In Max"), U::F("outMin", "Out Min"), U::F("outMax", "Out Max"), U::Tex("tex", 0)],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};

pub static PIXELATE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Pixelate_v2",
    frag: frag!("Ops.Gl.ImageCompose.Pixelate_v2", "att_pixelate.frag"),
    ports: &[P::Trigger("render"), P::Texture("Multiplier"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("width", 100.0), P::Float("height", 100.0), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::Tex("multiplierTex", 1), U::F("amount", "Amount"), U::F("amountX", "width"), U::F("amountY", "height")],
    textures: &[(1, "Multiplier")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| s.toggle_define("PIXELATE_TEXTURE", c.linked("Multiplier")),
    pre: no_pre,
};

pub static BARREL_DISTORTION_V3: Spec = Spec {
    name: "Ops.Gl.ImageCompose.BarrelDistortion_v3",
    frag: frag!("Ops.Gl.ImageCompose.BarrelDistortion_v3", "att_barreldistort.frag"),
    ports: &[P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("Intensity", 10.0), P::OutTrigger("Trigger")],
    uniforms: &[U::Tex("tex", 0), U::Computed("intensity"), U::F("amount", "Amount")],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: no_defines,
    pre: |c, s| {
        s.set_uniform("intensity", UniformValue::F1((c.num("Intensity") * (1.0 / c.src.width as f64)) as f32));
        true
    },
};

pub static VIGNETTE_V3: Spec = Spec {
    name: "vignette",
    frag: frag!("Ops.Gl.ImageCompose.Vignette_v3", "att_vignette.frag"),
    ports: &[P::Trigger("Render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::OutTrigger("Trigger"), P::Float("Strength", 1.0), P::Float("Radius", 0.3), P::Float("Sharp", 0.25), P::Float("Aspect", 1.0), P::Float("r", 0.0), P::Float("g", 0.0), P::Float("b", 0.0), P::Bool("Alpha", false)],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "Amount"), U::F("lensRadius1", "Radius"), U::F("aspect", "Aspect"), U::F("strength", "Strength"), U::F("sharp", "Sharp"), U::F3("vcol", ["r", "g", "b"])],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| s.toggle_define("ALPHA", c.bool("Alpha")),
    pre: no_pre,
};

pub static RGB_MULTIPLY: Spec = Spec {
    name: "Ops.Gl.ImageCompose.RgbMultiply",
    frag: frag!("Ops.Gl.ImageCompose.RgbMultiply", "att_rgbmul.frag"),
    ports: &[P::Trigger("render"), P::Float("r", 1.0), P::Float("g", 1.0), P::Float("b", 1.0), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("r", "r"), U::F("g", "g"), U::F("b", "b")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};

pub static TWIRL_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Twirl_v2",
    frag: frag!("Ops.Gl.ImageCompose.Twirl_v2", "att_twirl.frag"),
    ports: &[P::Trigger("Render"), P::Float("Amount", 0.0), P::Float("Radius", 0.0), P::Float("Center X", 0.5), P::Float("Center Y", 0.5), P::OutTrigger("Next")],
    uniforms: &[U::Tex("tex", 0), U::Computed("amount"), U::F("radius", "Radius"), U::F("centerX", "Center X"), U::F("centerY", "Center Y")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: |c, s| {
        s.set_uniform("amount", UniformValue::F1((c.num("Amount") * (1.0 / c.src.width as f64)) as f32));
        true
    },
};

pub static POSTERIZE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Posterize_v2",
    frag: frag!("Ops.Gl.ImageCompose.Posterize_v2", "att_posterize.frag"),
    ports: &[P::Trigger("Render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("levels", 2.0), P::OutTrigger("Trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("levels", "levels"), U::Computed("texWidth"), U::Computed("texHeight"), U::F("amount", "Amount")],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: no_defines,
    pre: |c, s| {
        s.set_uniform("texWidth", UniformValue::F1(c.src.width as f32));
        s.set_uniform("texHeight", UniformValue::F1(c.src.height as f32));
        true
    },
};

pub static KALEIDOSCOPE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Kaleidoscope_v2",
    frag: frag!("Ops.Gl.ImageCompose.Kaleidoscope_v2", "att_kaleidoscope.frag"),
    ports: &[P::Trigger("Render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("Sides", 10.0), P::Float("Angle", 0.0), P::Float("Slide X", 0.0), P::Float("Slide Y", 0.0), P::Float("Center X", 0.5), P::Float("Center Y", 0.5), P::Bool("Aspect Ratio", true), P::OutTrigger("Next")],
    uniforms: &[U::F("sides", "Sides"), U::F("angle", "Angle"), U::F("slidex", "Slide X"), U::F("slidey", "Slide Y"), U::F("centerX", "Center X"), U::F("centerY", "Center Y"), U::F("amount", "Amount"), U::Computed("aspect"), U::Tex("tex", 0)],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: no_defines,
    pre: |c, s| {
        s.set_uniform("aspect", UniformValue::F1(if c.bool("Aspect Ratio") { c.aspect } else { 1.0 }));
        true
    },
};

pub static WAVEFORM_GRADIENT_V4: Spec = Spec {
    name: "Ops.Gl.ImageCompose.WaveformGradient_v4",
    frag: frag!("Ops.Gl.ImageCompose.WaveformGradient_v4", "att_waveform_v2.frag"),
    ports: &[P::Trigger("render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::Str("Mode", "Sine"), P::Float("Frequency", 4.0), P::Float("Pow factor", 6.0), P::Float("Offset", 0.0), P::Float("Rotate", 0.0), P::Float("r", 1.0), P::Float("g", 1.0), P::Float("b", 1.0), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("uFreq", "Frequency"), U::F("uOffset", "Offset"), U::F("uPow", "Pow factor"), U::F("uRotate", "Rotate"), U::F("amount", "Amount"), U::F("r", "r"), U::F("g", "g"), U::F("b", "b")],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        let m = c.str("Mode");
        s.toggle_define("MODE_SAW", m == "Sawtooth");
        s.toggle_define("MODE_SINE", m == "Sine");
        s.toggle_define("MODE_TRI", m == "Triangle");
        s.toggle_define("MODE_SQR", m == "Square");
    },
    pre: no_pre,
};

pub static FBM_NOISE_V2: Spec = Spec {
    name: "fbmnoise",
    frag: frag!("Ops.Gl.ImageCompose.Noise.FBMNoise_v2", "att_fbmnoise.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::AlphaMask, P::Float("r", 1.0), P::Float("g", 1.0), P::Float("b", 1.0), P::OutTrigger("trigger"),
        P::Float("scale", 2.0), P::Float("anim", 0.0), P::Float("scrollX", 9.0), P::Float("scrollY", 0.0), P::Float("repeat", 1.0), P::Float("aspect", 1.0),
        P::Bool("Layer 1", true), P::Bool("Layer 2", true), P::Bool("Layer 3", true), P::Bool("Layer 4", true), P::Bool("Tileable", false),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("scale", "scale"), U::F("anim", "anim"), U::F("scrollX", "scrollX"), U::F("scrollY", "scrollY"), U::F("repeat", "repeat"), U::Computed("aspect"),
        U::Bool("layer1", "Layer 1"), U::Bool("layer2", "Layer 2"), U::Bool("layer3", "Layer 3"), U::Bool("layer4", "Layer 4"), U::F3("color", ["r", "g", "b"]), U::F("amount", "Amount"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| s.toggle_define("DO_TILEABLE", c.bool("Tileable")),
    pre: |c, s| {
        s.set_uniform("aspect", UniformValue::F1(c.src.width as f32 / c.src.height as f32));
        true
    },
};

pub static EDGE_DETECTION_V4: Spec = Spec {
    name: "Ops.Gl.ImageCompose.EdgeDetection_v4",
    frag: frag!("Ops.Gl.ImageCompose.EdgeDetection_v4", "att_edgedetect.frag"),
    ports: &[P::Trigger("Render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("Strength", 4.0), P::Float("Width", 0.1), P::Float("Mul Color", 0.0), P::OutTrigger("Trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "Amount"), U::F("strength", "Strength"), U::F("width", "Width"), U::Computed("texWidth"), U::Computed("texHeight"), U::F("mulColor", "Mul Color")],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: no_defines,
    pre: |c, s| {
        s.set_uniform("texWidth", UniformValue::F1(c.src.width as f32));
        s.set_uniform("texHeight", UniformValue::F1(c.src.height as f32));
        true
    },
};

fn mask_source_defines(c: &Ctx, s: &mut Shader, tex: &str, source: &str, inv: &str) {
    s.toggle_define("HAS_MASK", c.linked(tex));
    let m = c.str(source);
    for (d, v) in [("MASK_SRC_R", "R"), ("MASK_SRC_G", "G"), ("MASK_SRC_B", "B"), ("MASK_SRC_A", "A"), ("MASK_SRC_LUM", "Lum")] {
        s.toggle_define(d, m == v);
    }
    s.toggle_define("MASK_INV", c.bool(inv));
}

pub static WOBBLE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Wobble_v2",
    frag: frag!("Ops.Gl.ImageCompose.Wobble_v2", "att_wobble.frag"),
    ports: &[P::Trigger("Render"), P::Float("time", 0.0), P::Float("SpeedX", 4.0), P::Float("SpeedY", 8.0), P::Float("RepeatX", 11.0), P::Float("RepeatY", 11.0), P::Float("Multiply", 0.01), P::Texture("Amount Map"), P::Str("Source Amount Map", "R"), P::Bool("Invert Amount Map", false), P::OutTrigger("Trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("time", "time"), U::F("speedX", "SpeedX"), U::F("speedY", "SpeedY"), U::F("repeatX", "RepeatX"), U::F("repeatY", "RepeatY"), U::F("mul", "Multiply"), U::Tex("texMask", 1)],
    textures: &[(1, "Amount Map")],
    blend: None,
    defines: |c, s| mask_source_defines(c, s, "Amount Map", "Source Amount Map", "Invert Amount Map"),
    pre: no_pre,
};

pub static ZOOM_BLUR_V2: Spec = Spec {
    name: "zoomblur",
    frag: frag!("Ops.Gl.ImageCompose.ZoomBlur_v2", "att_zoomblur.frag"),
    ports: &[P::Trigger("render"), P::Float("Strength", 0.5), P::Float("Samples", 40.0), P::Float("X", 0.0), P::Float("Y", 0.0), P::Texture("Strength Map"), P::Str("Source Strength Map", "R"), P::Bool("Invert Strength Map", false), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::Tex("texMask", 1), U::F("x", "X"), U::F("y", "Y"), U::F("strength", "Strength")],
    textures: &[(1, "Strength Map")],
    blend: None,
    defines: |c, s| {
        mask_source_defines(c, s, "Strength Map", "Source Strength Map", "Invert Strength Map");
        s.define("NUM_SAMPLES", &format!("{}.0", c.num("Samples")));
    },
    pre: |c, _| c.num("Strength") > 0.0,
};

// ---------------------------------------------------------------------------------------------
// Ops.Gl.Meshes.FullscreenRectangle_v2

struct FullscreenRectangleV2 {
    scale: PortId,
    offset: PortId,
    flip: [PortId; 2], // Y, X
    texture: PortId,
    trigger: PortId,
    shader: ShaderId,
    mesh: Option<crate::cgl::Mesh>,
    size: (i32, i32),
    built_flip: (bool, bool),
}

pub fn fullscreen_rectangle_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let scale = b.in_string("Scale", "Fit");
    let offset = b.in_float("Offset", 0.0);
    let flip = [b.in_bool("Flip Y", false), b.in_bool("Flip X", false)];
    let texture = b.in_texture("Texture");
    let trigger = b.out_trigger("trigger");
    let mut s = Shader::new("fullscreenrectangle", include_str!("../../shaders/ops/Ops.Gl.Meshes.FullscreenRectangle_v2/att_shader.vert"), include_str!("../../shaders/ops/Ops.Gl.Meshes.FullscreenRectangle_v2/att_shader.frag"));
    s.set_modules(&["MODULE_VERTEX_POSITION", "MODULE_COLOR", "MODULE_BEGIN_FRAG"]);
    s.add_uniform(Stage::Frag, "tex", UniformValue::Tex(0));
    s.add_uniform(Stage::Vert, "texScale", UniformValue::F2([1.0, 1.0]));
    s.add_uniform(Stage::Vert, "texOffset", UniformValue::F2([0.0, 0.0]));
    let shader = b.e.cgl.add_shader(s);
    Box::new(FullscreenRectangleV2 { scale, offset, flip, texture, trigger, shader, mesh: None, size: (0, 0), built_flip: (false, false) })
}

impl Op for FullscreenRectangleV2 {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let vp = e.cgl.viewport;
        let (w, h) = (vp[2], vp[3]);
        let flip = (e.bool(self.flip[0]), e.bool(self.flip[1]));
        if self.mesh.is_none() || self.size != (w, h) || self.built_flip != flip {
            let (wf, hf) = (w as f32, h as f32);
            let mut tc = if flip.0 { vec![1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0] } else { vec![1.0, 1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0] };
            if flip.1 {
                tc[0] = 0.0;
                tc[2] = 1.0;
                tc[4] = 0.0;
                tc[6] = 1.0;
            }
            let g = crate::cgl::Geometry {
                vertices: vec![wf, hf, 0.0, 0.0, hf, 0.0, wf, 0.0, 0.0, 0.0, 0.0, 0.0],
                tex_coords: tc,
                normals: [0.0, 0.0, 1.0].repeat(4),
                tangents: [-1.0, 0.0, 0.0].repeat(4),
                indices: vec![2, 1, 0, 3, 1, 2],
                ..Default::default()
            };
            // `if (!mesh) mesh = new CGL.Mesh(cgl, geom); else mesh.setGeom(geom);`
            let existed = self.mesh.is_some();
            if let Some(mut m) = self.mesh.take() {
                m.dispose(&e.cgl.gl);
            }
            self.mesh = Some(if existed { crate::cgl::Mesh::with_geom(&e.cgl.gl, &g) } else { crate::cgl::Mesh::new(&e.cgl.gl, &g) });
            e.cgl.state.vao = 0;
            self.size = (w, h);
            self.built_flip = flip;
        }
        let tex = e.texture(self.texture);
        let mode = e.get(self.scale).as_str();
        // updateTexScale ("Cover" crops the texture; "Fit" uses a viewport instead)
        let (mut sc, mut off) = ([1.0f32, 1.0], [0.0f32, 0.0]);
        if let (Some(t), "Cover", true) = (&tex, mode.as_str(), w > 0 && h > 0) {
            let tr = t.width as f64 / t.height as f64;
            let vr = w as f64 / h as f64;
            let o = e.num(self.offset);
            if tr > vr {
                let sx = vr / tr;
                sc = [sx as f32, 1.0];
                off = [((if flip.1 { -1.0 } else { 1.0 }) * o * (1.0 - sx) / 2.0) as f32, 0.0];
            } else {
                let sy = tr / vr;
                sc = [1.0, sy as f32];
                off = [0.0, ((if flip.0 { 1.0 } else { -1.0 }) * o * (1.0 - sy) / 2.0) as f32];
            }
        }
        {
            let s = &mut e.cgl.shaders[self.shader];
            s.set_uniform("texScale", UniformValue::F2(sc));
            s.set_uniform("texOffset", UniformValue::F2(off));
        }
        e.cgl.push_p_matrix();
        e.cgl.set_projection(glm::ortho(0.0, w as f64, h as f64, 0.0, -10.0, 1000.0));
        e.cgl.push_model_matrix();
        e.cgl.set_model(glm::identity());
        e.cgl.push_view_matrix();
        e.cgl.set_view(glm::identity());
        let fit = mode == "Fit" && tex.is_some();
        if let (true, Some(t)) = (fit, &tex) {
            let rat = t.width as f64 / t.height as f64;
            let (mut hh, mut ww) = (h as f64, h as f64 * rat);
            if ww > w as f64 {
                hh = w as f64 / rat;
                ww = w as f64;
            }
            let o = e.num(self.offset);
            // WebGL viewport takes integers: JavaScript passes floats and the browser truncates
            e.cgl.push_viewport(((w as f64 - ww) / 2.0 * (1.0 + o)) as i32, ((h as f64 - hh) / 2.0 * (1.0 - o)) as i32, ww as i32, hh as i32);
        }
        let mesh = self.mesh.take().unwrap();
        if let Some(t) = &tex {
            e.cgl.set_texture(0, t.tex);
            e.cgl.push_shader(self.shader);
            e.cgl.draw(&mesh);
            e.cgl.pop_shader();
        } else {
            e.cgl.draw(&mesh);
        }
        self.mesh = Some(mesh);
        unsafe { (e.cgl.gl.Clear)(crate::gl::DEPTH_BUFFER_BIT) };
        e.cgl.pop_p_matrix();
        e.cgl.pop_model_matrix();
        e.cgl.pop_view_matrix();
        if fit {
            e.cgl.pop_viewport();
        }
        e.trigger(self.trigger);
    }
}

// ---------------------------------------------------------------------------------------------
// Hue, ClampTexture_v2, ColorMap_v2, Noise.PerlinNoise_v2, Noise.CellularNoise_v2, Blur,
// FastBlur_v2

pub static HUE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Hue",
    frag: frag!("Ops.Gl.ImageCompose.Hue", "att_hue.frag"),
    ports: &[P::Trigger("render"), P::Float("hue", 1.0), P::Texture("Mask"), P::Texture("Offset"), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::Tex("texMask", 1), U::Tex("texOffset", 2), U::F("hue", "hue")],
    textures: &[(1, "Mask"), (2, "Offset")],
    blend: None,
    defines: |c, s| {
        // CGL.Shader defines HAS_TEXTURES when the shader has sampler uniforms
        s.define("HAS_TEXTURES", "");
        s.toggle_define("TEX_MASK", c.texture("Mask"));
        s.toggle_define("TEX_OFFSET", c.texture("Offset"));
    },
    pre: no_pre,
};

pub static CLAMP_TEXTURE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.ClampTexture_v2",
    frag: frag!("Ops.Gl.ImageCompose.ClampTexture_v2", "att_clampShader.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Str("Mode", "Clamp"),
        P::Bool("R", true), P::Float("R Min", 0.0), P::Float("R Max", 1.0),
        P::Bool("G", true), P::Float("G Min", 0.0), P::Float("G Max", 1.0),
        P::Bool("B", true), P::Float("B Min", 0.0), P::Float("B Max", 1.0),
        P::OutTrigger("trigger"),
    ],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "Amount"), U::F("minR", "R Min"), U::F("maxR", "R Max"), U::F("minG", "G Min"), U::F("maxG", "G Max"), U::F("minB", "B Min"), U::F("maxB", "B Max")],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        s.toggle_define("CLAMP_R", c.bool("R"));
        s.toggle_define("CLAMP_G", c.bool("G"));
        s.toggle_define("CLAMP_B", c.bool("B"));
        let m = c.str("Mode");
        s.toggle_define("CLAMP", m == "Clamp");
        s.toggle_define("REMAP", m == "Remap");
        s.toggle_define("REMAP_SMOOTH", m == "Remap smooth");
    },
    pre: no_pre,
};

pub static COLOR_MAP_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.ColorMap_v2",
    frag: frag!("Ops.Gl.ImageCompose.ColorMap_v2", "att_colormap.frag"),
    ports: &[P::Trigger("render"), P::OutTrigger("trigger"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Texture("Gradient"), P::Str("Method", "Luminance"), P::Float("Min", 0.0), P::Float("Max", 1.0), P::Float("Position", 0.5)],
    uniforms: &[U::Tex("tex", 0), U::Tex("gradient", 1), U::F("pos", "Position"), U::F("vmin", "Min"), U::F("vmax", "Max"), U::F("amount", "Amount")],
    textures: &[(1, "Gradient")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        let m = c.str("Method");
        s.toggle_define("METH_LUMI", m == "Luminance");
        s.toggle_define("METH_CHANNELS", m == "Channels");
    },
    pre: no_pre,
};

/// ColorMap_v2 returns before triggering on when no gradient texture is set.
struct ColorMapV2(Effect);

pub fn color_map_v2(b: &mut Builder) -> Box<dyn Op> {
    Box::new(ColorMapV2(new_effect(b, &COLOR_MAP_V2)))
}

impl Op for ColorMapV2 {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if e.cgl.current_effect.is_none() || e.texture(self.0.ports["Gradient"]).is_none() {
            return;
        }
        self.0.triggered(e, p);
    }
}

fn offset_map_defines(c: &Ctx, s: &mut Shader) {
    s.toggle_define("HAS_TEX_OFFSETMAP", c.texture("Offset"));
    s.toggle_define("HAS_TEX_MASK", c.texture("Mask"));
    for axis in ["X", "Y", "Z"] {
        let v = c.str(&format!("Offset {axis}"));
        for ch in ["R", "G", "B"] {
            s.toggle_define(&format!("OFFSET_{axis}_{ch}"), v == ch);
        }
    }
}

/// inSwitch("Harmonics", ["1".."5"]): the uniform takes parseFloat of the selection
fn harmonics(c: &Ctx) -> f32 {
    c.num("Harmonics") as f32
}

pub static PERLIN_NOISE_V2: Spec = Spec {
    name: "perlinnoise",
    frag: frag!("Ops.Gl.ImageCompose.Noise.PerlinNoise_v2", "att_perlinnoise3d.frag"),
    ports: &[
        P::Trigger("render"), P::Texture("Mask"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::Str("Color", "Mono"),
        P::Float("Scale", 8.0), P::Float("Multiply", 1.0), P::Str("Value", "0-1"), P::Str("Harmonics", "1"),
        P::Float("X", 0.0), P::Float("Y", 0.0), P::Float("Z", 0.0), P::OutTrigger("trigger"),
        P::Texture("Offset"), P::Float("Offset Multiply", 1.0), P::Str("Offset X", "None"), P::Str("Offset Y", "None"), P::Str("Offset Z", "R"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::Tex("texOffsetZ", 1), U::Tex("texMask", 2), U::F("z", "Z"), U::F("x", "X"), U::F("y", "Y"), U::F("scale", "Scale"),
        U::F("amount", "Amount"), U::F("rangeMul", "Multiply"), U::F("offMul", "Offset Multiply"), U::Computed("aspect"), U::Computed("harmonics"),
    ],
    textures: &[(1, "Offset"), (2, "Mask")],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        let m = c.str("Color");
        s.toggle_define("NO_CHANNEL_R", m == "G" || m == "B");
        s.toggle_define("NO_CHANNEL_G", m == "R" || m == "B");
        s.toggle_define("NO_CHANNEL_B", m == "R" || m == "G");
        offset_map_defines(c, s);
        s.toggle_define("RANGE_MIN1", c.str("Value") == "-1-1");
        s.toggle_define("RGB", m == "RGB");
        s.toggle_define("HARMONICS", harmonics(c) > 1.0);
    },
    pre: |c, s| {
        s.set_uniform("aspect", UniformValue::F1(c.aspect));
        s.set_uniform("harmonics", UniformValue::F1(harmonics(c)));
        true
    },
};

pub static CELLULAR_NOISE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.CellularNoise_v2",
    frag: frag!("Ops.Gl.ImageCompose.Noise.CellularNoise_v2", "att_cellularnoise3d.frag"),
    ports: &[
        P::Trigger("render"), P::Texture("Mask"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0),
        P::Float("X", 0.0), P::Float("Y", 0.0), P::Float("Z", 0.0), P::Float("Scale", 5.0), P::Str("Harmonics", "1"), P::Bool("Tileable", false),
        P::OutTrigger("trigger"),
        P::Texture("Offset"), P::Float("Offset Multiply", 1.0), P::Str("Offset X", "None"), P::Str("Offset Y", "None"), P::Str("Offset Z", "R"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::Tex("texOffsetZ", 1), U::Tex("texMask", 2), U::F("amount", "Amount"), U::F("z", "Z"), U::F("x", "X"), U::F("y", "Y"),
        U::F("scale", "Scale"), U::F("offMul", "Offset Multiply"), U::Computed("aspect"), U::Computed("harmonics"),
    ],
    textures: &[(1, "Offset"), (2, "Mask")],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("DO_TILEABLE", c.bool("Tileable"));
        offset_map_defines(c, s);
    },
    pre: |c, s| {
        s.set_uniform("aspect", UniformValue::F1(c.aspect));
        s.set_uniform("harmonics", UniformValue::F1(harmonics(c)));
        true
    },
};

/// direction switch ("both" / "horizontal" / "vertical") -> (vertical pass, horizontal pass)
fn blur_passes(dir: &str) -> (bool, bool) {
    match dir {
        "horizontal" => (false, true),
        "vertical" => (true, false),
        _ => (true, true),
    }
}

// Ops.Gl.ImageCompose.Blur

struct Blur {
    amount: PortId,
    direction: PortId,
    fast: PortId,
    mask: PortId,
    next: PortId,
    shader: ShaderId,
}

pub fn blur(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let next = b.out_trigger("trigger");
    let amount = b.in_float("amount", 10.0); // inFloat("amount") followed by amount.set(10)
    let direction = b.in_string("direction", "both");
    let fast = b.in_bool("Fast", true);
    let mut s = Shader::new("blur", DEFAULT_VERT, frag!("Ops.Gl.ImageCompose.Blur", "att_blur.frag"));
    for (name, v) in [("tex", UniformValue::Tex(0)), ("dirX", UniformValue::F1(0.0)), ("dirY", UniformValue::F1(0.0)), ("width", UniformValue::F1(0.0)), ("height", UniformValue::F1(0.0)), ("amount", UniformValue::F1(10.0)), ("imageMask", UniformValue::Tex(1))] {
        s.add_uniform(Stage::Undeclared, name, v);
    }
    let shader = b.e.cgl.add_shader(s);
    let mask = b.in_texture("mask");
    Box::new(Blur { amount, direction, fast, mask, next, shader })
}

impl Op for Blur {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let Some(fx) = e.cgl.current_effect.clone() else { return };
        let mask = e.texture(self.mask);
        let src = fx.borrow().current_source();
        let (fast, amount) = (e.bool(self.fast), e.num(self.amount) as f32);
        {
            let s = &mut e.cgl.shaders[self.shader];
            s.toggle_define("FASTBLUR", fast);
            s.toggle_define("HAS_MASK", mask.is_some());
            s.set_uniform("amount", UniformValue::F1(amount));
            s.set_uniform("width", UniformValue::F1(src.width as f32));
            s.set_uniform("height", UniformValue::F1(src.height as f32));
        }
        let (vertical, horizontal) = blur_passes(&e.get(self.direction).as_str());
        e.cgl.push_shader(self.shader);
        for (on, dir) in [(vertical, [0.0, 1.0]), (horizontal, [1.0, 0.0])] {
            if !on {
                continue;
            }
            e.cgl.effect_bind();
            let src = fx.borrow().current_source();
            e.cgl.set_texture(0, src.tex);
            if let Some(m) = &mask {
                e.cgl.set_texture(1, m.tex);
            }
            let s = &mut e.cgl.shaders[self.shader];
            s.set_uniform("dirX", UniformValue::F1(dir[0]));
            s.set_uniform("dirY", UniformValue::F1(dir[1]));
            e.cgl.effect_finish();
        }
        e.cgl.pop_shader();
        e.trigger(self.next);
    }
}

// Ops.Gl.ImageCompose.FastBlur_v2

struct FastBlurV2 {
    passes: PortId,
    clamp: PortId,
    direction: PortId,
    mask: PortId,
    mask_invert: PortId,
    next: PortId,
    shader: ShaderId,
}

/// Passes of a blur: each reaches further (1 + i * i pixels), so more than this only cost time.
pub const MAX_PASSES: f64 = 1000.0;

pub fn fast_blur_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let next = b.out_trigger("trigger");
    let passes = b.in_float("Passes", 3.0);
    let clamp = b.in_bool("Clamp", false);
    let direction = b.in_string("direction", "both");
    let mask = b.in_texture("Mask");
    let mask_invert = b.in_bool("Mask Invert", false);
    let mut s = Shader::new("fastblur", frag!("Ops.Gl.ImageCompose.FastBlur_v2", "att_blur.vert"), frag!("Ops.Gl.ImageCompose.FastBlur_v2", "att_blur.frag"));
    for (name, v) in [("tex", UniformValue::Tex(0)), ("dirX", UniformValue::F1(0.0)), ("dirY", UniformValue::F1(0.0)), ("width", UniformValue::F1(0.0)), ("height", UniformValue::F1(0.0)), ("pass", UniformValue::F1(0.0)), ("amount", UniformValue::F1(3.0)), ("texMask", UniformValue::Tex(1))] {
        s.add_uniform(Stage::Undeclared, name, v);
    }
    let shader = b.e.cgl.add_shader(s);
    Box::new(FastBlurV2 { passes, clamp, direction, mask, mask_invert, next, shader })
}

impl Op for FastBlurV2 {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let Some(fx) = e.cgl.current_effect.clone() else { return };
        let src = fx.borrow().current_source();
        let num_passes = e.limit("FastBlur passes", e.num(self.passes), MAX_PASSES);
        let mask = e.texture(self.mask);
        {
            let (linked, clamp, inv) = (e.is_linked(self.mask), e.bool(self.clamp), e.bool(self.mask_invert));
            let s = &mut e.cgl.shaders[self.shader];
            s.toggle_define("CLAMP", clamp);
            s.toggle_define("USE_MASK", linked);
            s.toggle_define("MASK_INVERT", inv);
            s.set_uniform("width", UniformValue::F1(src.width as f32));
            s.set_uniform("height", UniformValue::F1(src.height as f32));
            s.set_uniform("amount", UniformValue::F1(num_passes as f32));
        }
        if let Some(m) = &mask {
            e.cgl.set_texture(1, m.tex);
        }
        let (vertical, horizontal) = blur_passes(&e.get(self.direction).as_str());
        let mut i = 0.0;
        while i < num_passes {
            e.cgl.push_shader(self.shader);
            e.cgl.shaders[self.shader].set_uniform("pass", UniformValue::F1((i / num_passes) as f32));
            let step = (1.0 + i * i) as f32;
            for (on, dir) in [(vertical, [0.0, step]), (horizontal, [step, 0.0])] {
                if !on {
                    continue;
                }
                e.cgl.effect_bind();
                let src = fx.borrow().current_source();
                e.cgl.set_texture(0, src.tex);
                let s = &mut e.cgl.shaders[self.shader];
                s.set_uniform("dirX", UniformValue::F1(dir[0]));
                s.set_uniform("dirY", UniformValue::F1(dir[1]));
                e.cgl.effect_finish();
            }
            e.cgl.pop_shader();
            i += 1.0;
        }
        e.trigger(self.next);
    }
}

// ---------------------------------------------------------------------------------------------
// imagecompose2: DrawImage_v3, Clarity, Fog_v4, ChromaticAberration_v2, Noise.GlitchNoise_v2,
// PixelDisplacement_v3, ScrollTexture, ImageComposeSnapshot

/// An effect whose shader uses the op's own vertex shader instead of the default one.
fn new_effect_with_vert(b: &mut Builder, spec: &'static Spec, vert: &str) -> Effect {
    let fx = new_effect(b, spec);
    let old = std::mem::replace(&mut b.e.cgl.shaders[fx.shader], Shader::new("", "", ""));
    let mut s = Shader::new(spec.name, vert, spec.frag);
    s.uniforms = old.uniforms;
    b.e.cgl.shaders[fx.shader] = s;
    fx
}

pub static DRAW_IMAGE_V3: Spec = Spec {
    name: "drawimage",
    frag: frag!("Ops.Gl.ImageCompose.DrawImage_v3", "att_drawimage.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("blendMode"), P::Float("amount", 1.0), P::Texture("Image"), P::Bool("Premultiplied", false),
        P::Bool("Alpha Mask", false), P::Bool("removeAlphaSrc", false), P::Texture("Mask"), P::Str("Mask Src", "luminance"),
        P::Bool("Invert alpha channel", false), P::Bool("Aspect Ratio", false), P::Str("Stretch Axis", "X"), P::Float("Position", 0.0),
        P::Bool("Crop", false), P::OutTrigger("trigger"), P::Bool("flip x", false), P::Bool("flip y", false), P::Bool("Transform", false),
        P::Float("Scale X", 1.0), P::Float("Scale Y", 1.0), P::Float("Position X", 0.0), P::Float("Position Y", 0.0), P::Float("Rotation", 0.0),
        P::Bool("Clip Repeat", false),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::Tex("image", 1), U::Tex("imageAlpha", 2), U::Computed("aspectTex"), U::F("aspectPos", "Position"),
        U::F("scaleX", "Scale X"), U::F("scaleY", "Scale Y"), U::F("posX", "Position X"), U::F("posY", "Position Y"), U::F("rotate", "Rotation"),
        U::F("amount", "amount"),
    ],
    textures: &[(1, "Image"), (2, "Mask")],
    blend: Some(("blendMode", "amount", false)),
    defines: |c, s| {
        // CGL.Shader defines HAS_TEXTURES when the shader has sampler uniforms
        s.define("HAS_TEXTURES", "");
        s.toggle_define("TEX_TRANSFORM", c.bool("Transform"));
        // updateAspectRatio: the axis / crop defines are set whether or not "Aspect Ratio" is on
        s.toggle_define("ASPECT_RATIO", c.bool("Aspect Ratio"));
        s.toggle_define("ASPECT_CROP", c.bool("Crop"));
        let axis = c.str("Stretch Axis");
        s.toggle_define("ASPECT_AXIS_X", axis == "X");
        s.toggle_define("ASPECT_AXIS_Y", axis == "Y");
        s.toggle_define("REMOVE_ALPHA_SRC", c.bool("removeAlphaSrc"));
        s.toggle_define("ALPHA_MASK", c.bool("Alpha Mask"));
        s.toggle_define("CLIP_REPEAT", c.bool("Clip Repeat"));
        s.toggle_define("HAS_TEXTUREALPHA", c.texture("Mask"));
        s.toggle_define("TEX_FLIP_X", c.bool("flip x"));
        s.toggle_define("TEX_FLIP_Y", c.bool("flip y"));
        s.toggle_define("INVERT_ALPHA", c.bool("Invert alpha channel"));
        let src = c.str("Mask Src");
        s.toggle_define("ALPHA_FROM_LUMINANCE", src == "luminance");
        // the JavaScript op compares with "luminance_inv", which the dropdown never yields
        s.toggle_define("ALPHA_FROM_INV_UMINANCE", src == "luminance_inv");
        s.toggle_define("PREMUL", c.bool("Premultiplied"));
    },
    pre: |c, s| {
        let Some(img) = c.e.texture(c.ports["Image"]) else { return false };
        if c.num("amount") <= 0.0 {
            return false;
        }
        // 1 / (effect width / height) * (image width / height)
        let asp = 1.0 / c.aspect as f64 * (img.width as f64 / img.height as f64);
        s.set_uniform("aspectTex", UniformValue::F1(asp as f32));
        true
    },
};

/// DrawImage_v3 draws with cgl.pushBlendMode(BLEND_NONE): blending off for its pass.
struct DrawImageV3(Effect);

pub fn draw_image_v3(b: &mut Builder) -> Box<dyn Op> {
    Box::new(DrawImageV3(new_effect_with_vert(b, &DRAW_IMAGE_V3, frag!("Ops.Gl.ImageCompose.DrawImage_v3", "att_drawimage.vert"))))
}

impl Op for DrawImageV3 {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        e.cgl.push_blend(false);
        self.0.triggered(e, p);
        e.cgl.pop_blend();
    }
}

pub static CLARITY: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Clarity",
    frag: frag!("Ops.Gl.ImageCompose.Clarity", "att_clarity.frag"),
    ports: &[P::Trigger("Render"), P::OutTrigger("Trigger"), P::Float("amount", 0.5)],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "amount")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};

pub static FOG_V4: Spec = Spec {
    name: "Fog",
    frag: frag!("Ops.Gl.ImageCompose.Fog_v4", "att_fog.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("blendMode"), P::Float("Amount", 1.0), P::Texture("Depth Texture"), P::Texture("Gradient Texture"),
        P::Texture("Background Texture"), P::Float("Fog Start", 1.0), P::Float("Fog End", 8.0), P::Float("Fog Density", 1.0),
        P::Bool("Ignore Infinity", false), P::Float("nearplane", 0.1), P::Float("farplane", 20.0),
        P::Float("Fog R", 0.6), P::Float("Fog G", 0.6), P::Float("Fog B", 0.6), P::Float("Fog A", 1.0), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::F("inAmount", "Amount"), U::Tex("tex", 0), U::Tex("texDepth", 1), U::Tex("texGradient", 2), U::Tex("texBg", 3),
        U::F("farPlane", "farplane"), U::F("nearPlane", "nearplane"), U::Computed("aspectRatio"), U::Computed("inFogColor"),
        U::F("inFogDensity", "Fog Density"), U::F("inFogStart", "Fog Start"), U::F("inFogEnd", "Fog End"),
    ],
    textures: &[(1, "Depth Texture"), (2, "Gradient Texture"), (3, "Background Texture")],
    blend: Some(("blendMode", "Amount", false)),
    defines: no_defines,
    pre: |c, s| {
        if !c.texture("Depth Texture") {
            return false;
        }
        s.set_uniform("aspectRatio", UniformValue::F1((c.src.height as f64 / c.src.width as f64) as f32));
        s.set_uniform("inFogColor", UniformValue::F4(["Fog R", "Fog G", "Fog B", "Fog A"].map(|p| c.num(p) as f32)));
        true
    },
};

/// Fog_v4 only updates its defines (background / gradient texture, Ignore Infinity) on a render
/// after one of its two colour textures changed (the flag is never reset).
struct FogV4 {
    fx: Effect,
    textures_changed: bool,
}

pub fn fog_v4(b: &mut Builder) -> Box<dyn Op> {
    let fx = new_effect_with_vert(b, &FOG_V4, frag!("Ops.Gl.ImageCompose.Fog_v4", "att_fog.vert"));
    Box::new(FogV4 { fx, textures_changed: false })
}

impl Op for FogV4 {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if p == self.fx.ports["Gradient Texture"] || p == self.fx.ports["Background Texture"] {
            self.textures_changed = true;
        }
    }

    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if e.cgl.current_effect.is_none() {
            return;
        }
        if self.textures_changed {
            let bg = e.texture(self.fx.ports["Background Texture"]).is_some();
            let inf = e.bool(self.fx.ports["Ignore Infinity"]);
            let grad = e.texture(self.fx.ports["Gradient Texture"]).is_some();
            let s = &mut e.cgl.shaders[self.fx.shader];
            s.toggle_define("HAS_BG_TEX", bg);
            s.toggle_define("IGNORE_INF", inf);
            s.toggle_define("HAS_GRADIENT_TEX", grad);
        }
        self.fx.triggered(e, p);
    }
}

pub static CHROMATIC_ABERRATION_V2: Spec = Spec {
    name: "chromatic",
    frag: frag!("Ops.Gl.ImageCompose.ChromaticAberration_v2", "att_chromatic.frag"),
    ports: &[P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("Pixel", 5.0), P::Float("Lens Distort", 0.0), P::Bool("Smooth", false), P::Texture("Mask"), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::Computed("pixel"), U::Computed("onePixel"), U::Tex("texMask", 1), U::F("amount", "Amount"), U::F("lensDistort", "Lens Distort")],
    textures: &[(1, "Mask")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        s.toggle_define("SMOOTH", c.bool("Smooth"));
        s.toggle_define("MASK", c.texture("Mask"));
    },
    pre: |c, s| {
        let w = c.src.width as f64;
        s.set_uniform("pixel", UniformValue::F1((c.num("Pixel") * (1.0 / w)) as f32));
        s.set_uniform("onePixel", UniformValue::F1((1.0 / w) as f32));
        true
    },
};

pub static GLITCH_NOISE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.GlitchNoise_v2",
    frag: frag!("Ops.Gl.ImageCompose.Noise.GlitchNoise_v2", "att_glitchnoise.frag"),
    ports: &[
        P::Trigger("render"), P::Float("Amount", 1.0), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Seed", 0.0), P::Float("frequency", 1.0),
        P::Float("strength", 8.0), P::Float("Block size small x", 24.0), P::Float("Block size small y", 9.0), P::Float("Block size large x", 8.0),
        P::Float("Block size large y", 4.0), P::Float("Scroll X", 0.0), P::Float("Scroll Y", 0.0), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("amount", "Amount"), U::F("time", "Seed"), U::F("frequency", "frequency"), U::F("strength", "strength"),
        U::F("blockSizeA", "Block size small x"), U::F("blockSizeB", "Block size small y"), U::F("blockSizeC", "Block size large x"),
        U::F("blockSizeD", "Block size large y"), U::F("scrollX", "Scroll X"), U::F("scrollY", "Scroll Y"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: no_defines,
    pre: no_pre,
};

pub static PIXEL_DISPLACEMENT_V3: Spec = Spec {
    name: "Ops.Gl.ImageCompose.PixelDisplacement_v3",
    frag: frag!("Ops.Gl.ImageCompose.PixelDisplacement_v3", "att_pixeldisplace3.frag"),
    ports: &[
        P::Trigger("render"), P::Texture("displaceTex"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("amount X", 0.2),
        P::Float("amount Y", 0.2), P::Str("Wrap", "Mirror"), P::Str("Input", "Luminance"), P::Str("Zero Displace", "Grey"), P::OutTrigger("trigger"),
    ],
    uniforms: &[U::Tex("tex", 0), U::Tex("displaceTex", 1), U::F("amountX", "amount X"), U::F("amountY", "amount Y"), U::F("amount", "Amount")],
    textures: &[(1, "displaceTex")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        // updateZero / updateWrap / updateInput: remove a fixed list, define "<PREFIX>_" + value.
        // updateInput does not remove INPUT_GREEN / INPUT_BLUE, so those stay once set.
        for (prefix, port, removed) in [
            ("ZERO_", "Zero Displace", &["ZERO_BLACK", "ZERO_GREY"][..]),
            ("WRAP_", "Wrap", &["WRAP_CLAMP", "WRAP_REPEAT", "WRAP_MIRROR"][..]),
            ("INPUT_", "Input", &["INPUT_LUMINANCE", "INPUT_REDGREEN", "INPUT_RED"][..]),
        ] {
            let def = format!("{prefix}{}", c.str(port).to_uppercase());
            for r in removed {
                if *r != def {
                    s.toggle_define(r, false);
                }
            }
            s.toggle_define(&def, true);
        }
    },
    pre: no_pre,
};

pub static SCROLL_TEXTURE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.ScrollTexture",
    frag: frag!("Ops.Gl.ImageCompose.ScrollTexture", "att_scroll.frag"),
    ports: &[P::Trigger("render"), P::OutTrigger("trigger"), P::Float("amountX", 0.0), P::Float("amountY", 0.0), P::Texture("Mask"), P::Bool("Repeat", true)],
    uniforms: &[U::Tex("tex", 0), U::F("amountX", "amountX"), U::F("amountY", "amountY"), U::Tex("texMask", 1)],
    textures: &[(1, "Mask")],
    blend: None,
    defines: |c, s| {
        s.toggle_define("NO_REPEAT", !c.bool("Repeat"));
        // the op defines MASK, the shader checks HAS_MASK: the mask has no effect in cables
        s.toggle_define("MASK", c.texture("Mask"));
    },
    pre: no_pre,
};

// Ops.Gl.ImageCompose.ImageComposeSnapshot: copies the current image of the surrounding
// ImageCompose (CGL.CopyTexture "textureThief") and outputs it.

struct ImageComposeSnapshot {
    next: PortId,
    out_tex: PortId,
    shader: ShaderId,
    mesh: Option<crate::cgl::Mesh>,
    fb: Option<super::framebuffer::Framebuffer2>,
    settings: Option<(PixelFormat, Wrap, Filter)>,
}

pub fn image_compose_snapshot(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Update");
    let next = b.out_trigger("trigger");
    let out_tex = b.out_texture("Texture");
    // CopyTexture's default shaders (one render buffer)
    let vert = "\nIN vec3 vPosition;\nIN vec2 attrTexCoord;\nOUT vec2 texCoord;\nvoid main()\n{\n   texCoord=attrTexCoord;\n   gl_Position = vec4(vPosition,  1.0);\n}";
    let frag = "\nIN vec2 texCoord;\nUNI sampler2D tex0;\n\nvoid main()\n{\n    outColor= texture(tex0,texCoord);\n\n}";
    let mut s = Shader::new("corelib copytexture textureThief", vert, frag);
    for (i, name) in ["tex", "tex1", "tex2", "tex3"].into_iter().enumerate() {
        s.add_uniform(Stage::Undeclared, name, UniformValue::Tex(i as i32));
    }
    let shader = b.e.cgl.add_shader(s);
    Box::new(ImageComposeSnapshot { next, out_tex, shader, mesh: None, fb: None, settings: None })
}

impl Op for ImageComposeSnapshot {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let Some(fx) = e.cgl.current_effect.clone() else { return };
        e.cgl.effect_end();
        let src = fx.borrow().current_source();
        let want = (src.format, src.wrap, src.filter);
        if self.settings != Some(want) {
            self.fb = None; // new CGL.CopyTexture
            self.settings = Some(want);
        }
        let empty = e.cgl.empty_texture();
        e.set_texture(self.out_tex, Some(empty));

        // CopyTexture.copy(tx)
        let (w, h) = (src.width, src.height);
        match &mut self.fb {
            Some(fb) => {
                let (w, h) = (if w <= 0 { 8 } else { w }, if h <= 0 { 8 } else { h });
                if fb.width != w || fb.height != h {
                    fb.set_size(w, h);
                }
            }
            None => self.fb = Some(super::framebuffer::Framebuffer2::new(&e.cgl.gl, w, h, src.format, 0, src.filter, src.wrap, true, true)),
        }
        if self.mesh.is_none() {
            // MESHES.getSimpleRect
            let g = crate::cgl::Geometry {
                vertices: vec![1.0, 1.0, 0.0, -1.0, 1.0, 0.0, 1.0, -1.0, 0.0, -1.0, -1.0, 0.0],
                tex_coords: vec![1.0, 1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0],
                normals: vec![0.0; 12],
                indices: vec![0, 1, 2, 2, 1, 3],
                ..Default::default()
            };
            self.mesh = Some(crate::cgl::Mesh::new(&e.cgl.gl, &g));
            e.cgl.state.vao = 0;
        }
        let fb = self.fb.as_ref().unwrap();
        fb.render_start(e);
        e.cgl.set_texture(0, src.tex);
        e.cgl.push_shader(self.shader);
        e.cgl.draw(self.mesh.as_ref().unwrap());
        e.cgl.pop_shader();
        fb.render_end(e);
        let color = fb.color.clone();
        e.set_texture(self.out_tex, Some(color));

        let target = fx.borrow().current_target();
        e.cgl.effect_begin(target.width, target.height);
        e.trigger(self.next);
    }
}

// Ops.Gl.ImageCompose.MultiDrawImage ---------------------------------------------------------------
// Up to 8 images blended onto the effect in one pass. The fragment source is generated: one
// USE_TEX_n define plus a _blend/cgl_blend function pair per linked texture.

const MULTI_NUM: usize = 8;

struct MultiDrawImage {
    next: PortId,
    texs: Vec<PortId>,
    blends: Vec<PortId>,
    masks: Vec<PortId>,
    mask_modes: Vec<PortId>,
    alphas: Vec<PortId>,
    amounts: Vec<PortId>,
    shader: ShaderId,
    /// the inputs the current source was generated from (needsUpdate)
    built: Option<String>,
}

pub fn multi_draw_image(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    b.in_bool("Mask Invert", false);
    let next = b.out_trigger("trigger");
    let mut s = Shader::new("MultiDrawImage", DEFAULT_VERT, "");
    let (mut texs, mut blends, mut masks, mut mask_modes, mut alphas, mut amounts) = (vec![], vec![], vec![], vec![], vec![], vec![]);
    for i in 1..=MULTI_NUM {
        texs.push(b.in_texture(&format!("Texture {i}")));
        blends.push(b.in_string(&format!("Blendmode {i}"), "normal"));
        masks.push(b.in_texture(&format!("Mask {i}")));
        mask_modes.push(b.in_string(&format!("Mask Source {i}"), "R"));
        alphas.push(b.in_string(&format!("Opacity {i}"), "Normal"));
        amounts.push(b.in_float(&format!("Amount {i}"), 1.0));
        s.add_uniform(Stage::Undeclared, &format!("tex{i}"), UniformValue::Tex(0));
        s.add_uniform(Stage::Undeclared, &format!("texMask{i}"), UniformValue::Tex(0));
        s.add_uniform(Stage::Undeclared, &format!("amount{i}"), UniformValue::F1(1.0));
    }
    s.add_uniform(Stage::Undeclared, "tex", UniformValue::Tex(0));
    let shader = b.e.cgl.add_shader(s);
    Box::new(MultiDrawImage { next, texs, blends, masks, mask_modes, alphas, amounts, shader, built: None })
}

/// getBlendCode of the JS op
fn multi_blend_code(idx: usize, name: &str, alpha: &str, has_mask: bool, mask_mode: &str) -> String {
    let mut s = format!("vec3 _blend{idx}(vec3 base,vec3 blend)\n{{\n   vec3 colNew=blend;\n");
    let overlay = "      #define BlendOverlayf(base, blend)  (base < 0.5 ? (2.0 * base * blend) : (1.0 - 2.0 * (1.0 - base) * (1.0 - blend)))\n      colNew=vec3(BlendOverlayf(base.r, blend.r),BlendOverlayf(base.g, blend.g),BlendOverlayf(base.b, blend.b));\n";
    s += match name {
        "multiply" => "       colNew=base*blend;\n",
        "multiply invert" => "       colNew=base* vec3(1.0)-blend;\n",
        "average" => "       colNew=((base + blend) / 2.0);\n",
        "add" => "       colNew=min(base + blend, vec3(1.0));\n",
        "substract" => "       colNew=max(base + blend - vec3(1.0), vec3(0.0));\n",
        "difference" => "       colNew=abs(base - blend);\n",
        "negation" => "       colNew=(vec3(1.0) - abs(vec3(1.0) - base - blend));\n",
        "exclusion" => "       colNew=(base + blend - 2.0 * base * blend);\n",
        "lighten" => "       colNew=max(blend, base);\n",
        "darken" => "       colNew=min(blend, base);\n",
        "overlay" | "hardlight" => overlay,
        "screen" => "      #define BlendScreenf(base, blend)       (1.0 - ((1.0 - base) * (1.0 - blend)))\n      colNew=vec3(BlendScreenf(base.r, blend.r),BlendScreenf(base.g, blend.g),BlendScreenf(base.b, blend.b));\n",
        "softlight" => "      #define BlendSoftLightf(base, blend)    ((blend < 0.5) ? (2.0 * base * blend + base * base * (1.0 - 2.0 * blend)) : (sqrt(base) * (2.0 * blend - 1.0) + 2.0 * base * (1.0 - blend)))\n      colNew=vec3(BlendSoftLightf(base.r, blend.r),BlendSoftLightf(base.g, blend.g),BlendSoftLightf(base.b, blend.b));\n",
        "color dodge" => "      #define BlendColorDodgef(base, blend)   ((blend == 1.0) ? blend : min(base / (1.0 - blend), 1.0))\n      colNew=vec3(BlendColorDodgef(base.r, blend.r),BlendColorDodgef(base.g, blend.g),BlendColorDodgef(base.b, blend.b));\n",
        "color burn" => "      #define BlendColorBurnf(base, blend)    ((blend == 0.0) ? blend : max((1.0 - ((1.0 - base) / blend)), 0.0))\n      colNew=vec3(BlendColorBurnf(base.r, blend.r),BlendColorBurnf(base.g, blend.g),BlendColorBurnf(base.b, blend.b));\n",
        _ => "",
    };
    s += &format!("   return colNew;\n}}\nvec4 cgl_blend{idx}(vec4 oldColor,vec4 newColor,float amount)\n{{\nfloat a=(amount*newColor.a);\n");
    if alpha == "Prev A" {
        s += "a*=oldColor.a;";
    }
    if alpha == "Prev R" {
        s += "a*=oldColor.r;";
    }
    s += &format!("vec4 col = vec4( _blend{idx}(oldColor.rgb, newColor.rgb), 1.0);\ncol = vec4( mix( col.rgb,oldColor.rgb, col.a * 1.0-amount), 1.0);\n");
    if has_mask {
        match mask_mode {
            "R" => s += &format!("newColor.a *= texture(texMask{idx},texCoord).r;\n"),
            "R inv" => s += &format!("newColor.a *= 1.0-texture(texMask{idx},texCoord).r;\n"),
            "A" => s += &format!("newColor.a *= texture(texMask{idx},texCoord).a;\n"),
            "A inv" => s += &format!("newColor.a *= 1.0-texture(texMask{idx},texCoord).a;\n"),
            _ => {}
        }
    }
    s += "col = vec4( mix( oldColor,col, newColor.a));\nreturn col;\n}\n\n";
    s
}

impl MultiDrawImage {
    fn update_source(&mut self, e: &mut Engine) {
        let mut key = String::new();
        for i in 0..MULTI_NUM {
            if e.is_linked(self.texs[i]) {
                key += &format!("{i}|{}|{}|{}|{};", e.get(self.blends[i]).as_str(), e.get(self.alphas[i]).as_str(), e.texture(self.masks[i]).is_some(), e.get(self.mask_modes[i]).as_str());
            }
        }
        if self.built.as_deref() == Some(key.as_str()) {
            return;
        }
        let (mut defines, mut code) = (String::new(), String::new());
        for i in 0..MULTI_NUM {
            if e.is_linked(self.texs[i]) {
                defines += &format!("#define USE_TEX_{}\n", i + 1);
                let mask = e.texture(self.masks[i]).is_some();
                code += &multi_blend_code(i + 1, &e.get(self.blends[i]).as_str(), &e.get(self.alphas[i]).as_str(), mask, &e.get(self.mask_modes[i]).as_str());
            }
        }
        let src = format!("{defines}\n{}", frag!("Ops.Gl.ImageCompose.MultiDrawImage", "att_invert.frag")).replace("{{BLENDCODE}}", &code);
        e.cgl.shaders[self.shader].set_source(DEFAULT_VERT, &src);
        self.built = Some(key);
    }
}

impl Op for MultiDrawImage {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let Some(fx) = e.cgl.current_effect.clone() else { return };
        self.update_source(e);
        let src = fx.borrow().current_source();
        {
            let s = &mut e.cgl.shaders[self.shader];
            for i in 0..MULTI_NUM {
                s.set_uniform(&format!("amount{}", i + 1), UniformValue::F1(e.ports[self.amounts[i]].value.num() as f32));
            }
        }
        e.cgl.push_shader(self.shader);
        e.cgl.effect_bind();
        e.cgl.set_texture(0, src.tex);
        let mut slot = 1u32;
        for i in 0..MULTI_NUM {
            for (port, name) in [(self.texs[i], format!("tex{}", i + 1)), (self.masks[i], format!("texMask{}", i + 1))] {
                if let Some(t) = e.texture(port) {
                    if slot < 16 {
                        e.cgl.shaders[self.shader].set_uniform(&name, UniformValue::Tex(slot as i32));
                        e.cgl.set_texture(slot, t.tex);
                        slot += 1;
                    }
                }
            }
        }
        e.cgl.push_blend(false);
        e.cgl.effect_finish();
        e.cgl.pop_blend();
        e.cgl.pop_shader();
        e.trigger(self.next);
    }
}
