//! Ops.Gl.TextureEffects.*: the old namespace of the ImageCompose ops. Most of these old versions are no
//! longer in the cables checkout: they were ported from the op code bundled in the corpus exports (the same code is
//! kept in conformance/legacy-ops for the reference runtime). Their shaders are in shaders/legacy/<op>/, copied
//! unchanged from the exports. Old names whose code equals a current op are registered next to that op.

use crate::cgl::{Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::Registry;
use crate::ops::gl::image_compose::effect::{blend_defines, DEFAULT_VERT, effect, no_pre, P, Spec, U};
use crate::ops::gl::textures::texture::{filter_of, hdr_format, wrap_of};
use crate::texture::{Filter, Texture, TextureEffect, Wrap};
use laterna_base_gl as gl;
use std::cell::RefCell;
use std::rc::Rc;

/// gl.blendFunc(SRC_ALPHA, ONE_MINUS_SRC_ALPHA): the same factors for colour and alpha
fn blend_func_src_alpha(e: &Engine) {
    let g = &e.cgl.gl;
    unsafe { (g.BlendFuncSeparate)(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA, gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA) };
}

// ---------------------------------------------------------------------------------------------
// Ops.Gl.TextureEffects.ImageCompose (v1)

struct ImageComposeV1 {
    use_vp: PortId,
    width: PortId,
    height: PortId,
    filter: PortId,
    wrap: PortId,
    hdr: PortId,
    next: PortId,
    tex_out: PortId,
    bg_alpha: PortId,
    out_ratio: PortId,
    shader: ShaderId,
    effect: Option<Rc<RefCell<TextureEffect>>>,
    tex: Option<Rc<Texture>>,
    reinit: bool,
    sel_filter: Filter,
    sel_wrap: Wrap,
}

pub fn image_compose_v1(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    // the constructor ends with r.set(true), a.set(640), o.set(360), i.set("linear"), l.set("repeat")
    let use_vp = b.in_bool("use viewport size", true);
    let width = b.in_float("width", 640.0);
    let height = b.in_float("height", 360.0);
    let filter = b.in_string("filter", "linear");
    let wrap = b.in_string("wrap", "repeat");
    let hdr = b.in_bool("HDR", false);
    let next = b.out_trigger("trigger");
    let tex_out = b.out_texture("texture_out");
    let bg_alpha = b.in_float("Background Alpha", 0.0);
    let out_ratio = b.out_number("Aspect Ratio");
    let frag = "\nuniform float a;\nvoid main()\n{\n   outColor= vec4(0.0,0.0,0.0,a);\n}";
    let mut s = Shader::new("imgcompose bg", DEFAULT_VERT, frag);
    s.add_uniform(Stage::Undeclared, "a", UniformValue::F1(0.0));
    let shader = b.e.cgl.add_shader(s);
    let empty = b.e.cgl.empty_texture();
    b.e.ports[tex_out].value = Value::Obj(empty);
    Box::new(ImageComposeV1 {
        use_vp, width, height, filter, wrap, hdr, next, tex_out, bg_alpha, out_ratio, shader,
        effect: None,
        tex: None,
        reinit: true,
        sel_filter: Filter::Linear,
        sel_wrap: Wrap::Repeat,
    })
}

impl ImageComposeV1 {
    /// A(): new effect and texture of the port size
    fn init(&mut self, e: &mut Engine) {
        let fix = |x: f64| if x.ceil() <= 0.0 || x.is_nan() { 8 } else { x.ceil() as i32 };
        let (w, h) = (fix(e.num(self.width)), fix(e.num(self.height)));
        let tex = Texture::new(&e.cgl.gl, w, h, self.sel_filter, self.sel_wrap, hdr_format(e.bool(self.hdr)), None);
        let mut fx = TextureEffect::new(&e.cgl.gl);
        fx.set_source_texture(tex.clone());
        self.effect = Some(Rc::new(RefCell::new(fx)));
        self.tex = Some(tex);
        let empty = e.cgl.empty_texture();
        e.set_texture(self.tex_out, Some(empty));
        self.reinit = false;
    }

    /// _(): follow the viewport (or the width/height ports)
    fn update_resolution(&mut self, e: &mut Engine) {
        if self.effect.is_none() {
            self.init(e);
        }
        let (x, v) = if e.bool(self.use_vp) {
            (e.cgl.viewport[2], e.cgl.viewport[3])
        } else {
            (e.num(self.width).ceil() as i32, e.num(self.height).ceil() as i32)
        };
        let t = self.tex.clone().unwrap();
        if (x != t.width || v != t.height) && x != 0 && v != 0 {
            e.set_num(self.height, v as f64);
            e.set_num(self.width, x as f64);
            let tex = Texture::resized(&e.cgl.gl, x, v, t.filter, t.wrap, t.format, None);
            e.set_num(self.out_ratio, x as f64 / v as f64);
            self.effect.as_ref().unwrap().borrow_mut().set_source_texture(tex.clone());
            self.tex = Some(tex.clone());
            let empty = e.cgl.empty_texture();
            e.set_texture(self.tex_out, Some(empty));
            e.set_texture(self.tex_out, Some(tex));
        }
    }
}

impl Op for ImageComposeV1 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.hdr {
            self.reinit = true;
        } else if p == self.filter || p == self.wrap {
            self.sel_filter = filter_of(&e.get(self.filter).as_str(), self.sel_filter);
            self.sel_wrap = wrap_of(&e.get(self.wrap).as_str(), self.sel_wrap);
            self.reinit = true;
        } else if p == self.use_vp || ((p == self.width || p == self.height) && !e.bool(self.use_vp)) {
            // only once the op renders: the effect needs the GL context state of a frame
            if self.effect.is_some() {
                self.update_resolution(e);
            }
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.effect.is_none() || self.reinit {
            self.init(e);
        }
        blend_func_src_alpha(e);
        self.update_resolution(e);
        let effect = self.effect.clone().unwrap();
        e.cgl.current_effect = Some(effect.clone());
        {
            let mut fx = effect.borrow_mut();
            fx.set_source_texture(self.tex.clone().unwrap());
            fx.start(None);
        }
        let target = effect.borrow().current_target();
        e.cgl.effect_begin(target.width, target.height);

        let a = e.num(self.bg_alpha) as f32;
        e.cgl.shaders[self.shader].set_uniform("a", UniformValue::F1(a));
        e.cgl.push_shader(self.shader);
        e.cgl.effect_bind();
        let src = effect.borrow().current_source();
        e.cgl.set_texture(0, src.tex);
        e.cgl.effect_finish();
        e.cgl.pop_shader();

        e.trigger(self.next);

        let result = effect.borrow().current_source();
        e.set_texture(self.tex_out, Some(result));
        e.cgl.effect_end();
        blend_func_src_alpha(e);
        e.cgl.current_effect = None;
    }
}

// ---------------------------------------------------------------------------------------------
// Ops.Gl.TextureEffects.Color and .Pixelate (old blend lib, uniforms declared by the shaders)

pub static COLOR_V1: Spec = Spec {
    name: "textureeffect color",
    frag: shader!("legacy/Ops.Gl.TextureEffects.Color/color.frag"),
    ports: &[P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Texture("Mask"), P::Bool("Mask Invert", false), P::Random("r"), P::Random("g"), P::Random("b"), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::Tex("mask", 1), U::F("r", "r"), U::F("g", "g"), U::F("b", "b"), U::F("amount", "Amount")],
    textures: &[(1, "Mask")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        s.toggle_define("MASK", c.texture("Mask"));
        s.toggle_define("INVERTMASK", c.bool("Mask Invert"));
    },
    pre: no_pre,
};

pub static PIXELATE_V1: Spec = Spec {
    name: "Ops.Gl.TextureEffects.Pixelate",
    frag: shader!("legacy/Ops.Gl.TextureEffects.Pixelate/pixelate.frag"),
    ports: &[P::Trigger("render"), P::Texture("Multiplier"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("width", 320.0), P::Float("height", 180.0), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::Tex("multiplierTex", 1), U::F("amount", "Amount"), U::F("amountX", "width"), U::F("amountY", "height")],
    textures: &[(1, "Multiplier")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| s.toggle_define("PIXELATE_TEXTURE", c.linked("Multiplier")),
    pre: no_pre,
};

// ---------------------------------------------------------------------------------------------
// Ops.Gl.TextureEffects.FastBlur (v1)

struct FastBlurV1 {
    amount: PortId,
    direction: PortId,
    next: PortId,
    shader: ShaderId,
}

pub fn fast_blur_v1(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let next = b.out_trigger("trigger");
    let amount = b.in_float("amount", 5.0);
    let mut s = Shader::new("", shader!("legacy/Ops.Gl.TextureEffects.FastBlur/fastblur.vert"), shader!("legacy/Ops.Gl.TextureEffects.FastBlur/fastblur.frag"));
    for (name, v) in [("tex", UniformValue::Tex(0)), ("dirX", UniformValue::F1(0.0)), ("dirY", UniformValue::F1(0.0)), ("width", UniformValue::F1(0.0)), ("height", UniformValue::F1(0.0)), ("pass", UniformValue::F1(0.0)), ("amount", UniformValue::F1(5.0))] {
        s.add_uniform(Stage::Undeclared, name, v);
    }
    let shader = b.e.cgl.add_shader(s);
    let direction = b.in_string("direction", "both");
    Box::new(FastBlurV1 { amount, direction, next, shader })
}

impl Op for FastBlurV1 {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let Some(fx) = e.cgl.current_effect.clone() else { return };
        let src = fx.borrow().current_source();
        let t = e.limit("FastBlur amount", e.num(self.amount), crate::ops::gl::image_compose::effect::MAX_PASSES);
        {
            let s = &mut e.cgl.shaders[self.shader];
            s.set_uniform("width", UniformValue::F1(src.width as f32));
            s.set_uniform("height", UniformValue::F1(src.height as f32));
            s.set_uniform("amount", UniformValue::F1(t as f32));
        }
        let dir = e.get(self.direction).as_str();
        let (vertical, horizontal) = match dir.as_str() {
            "horizontal" => (false, true),
            "vertical" => (true, false),
            "both" => (true, true),
            _ => (false, false), // p keeps its last value; only "both" before any change
        };
        let mut n = 0.0;
        while n < t {
            e.cgl.push_shader(self.shader);
            e.cgl.shaders[self.shader].set_uniform("pass", UniformValue::F1((n / t) as f32));
            let step = (1.0 + n * n) as f32;
            for (on, d) in [(vertical, [0.0, step]), (horizontal, [step, 0.0])] {
                if !on {
                    continue;
                }
                e.cgl.effect_bind();
                let src = fx.borrow().current_source();
                e.cgl.set_texture(0, src.tex);
                let s = &mut e.cgl.shaders[self.shader];
                s.set_uniform("dirX", UniformValue::F1(d[0]));
                s.set_uniform("dirY", UniformValue::F1(d[1]));
                e.cgl.effect_finish();
            }
            e.cgl.pop_shader();
            n += 1.0;
        }
        e.trigger(self.next);
    }
}

// ---------------------------------------------------------------------------------------------
// Ops.Gl.TextureEffects.DrawImage (v1)

struct DrawImageV1 {
    amount: PortId,
    blend: PortId,
    image: PortId,
    image_alpha: PortId,
    alpha_src: PortId,
    remove_alpha: PortId,
    invert_alpha: PortId,
    next: PortId,
    flip: [PortId; 2],
    transform: [PortId; 4], // scale, pos x, pos y, rotate
    /// TEX_TRANSFORM is defined once any transform value left its default, and never removed
    tex_transform: bool,
    shader: ShaderId,
}

pub fn draw_image_v1(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let amount = b.in_float("amount", 1.0);
    let blend = b.in_string("blendMode", "normal");
    let image = b.in_texture("image");
    let image_alpha = b.in_texture("imageAlpha");
    let alpha_src = b.in_string("alphaSrc", "alpha channel");
    let remove_alpha = b.in_bool("removeAlphaSrc", true);
    let invert_alpha = b.in_bool("invert alpha channel", false);
    let next = b.out_trigger("trigger");
    let mut s = Shader::new("drawimage", shader!("legacy/Ops.Gl.TextureEffects.DrawImage/drawimage.vert"), shader!("legacy/Ops.Gl.TextureEffects.DrawImage/drawimage.frag"));
    for (name, v) in [("tex", UniformValue::Tex(0)), ("image", UniformValue::Tex(1)), ("imageAlpha", UniformValue::Tex(2))] {
        s.add_uniform(Stage::Undeclared, name, v);
    }
    let flip = [b.in_bool("flip x", false), b.in_bool("flip y", false)];
    let transform = [b.in_float("scale", 1.0), b.in_float("pos x", 0.0), b.in_float("pos y", 0.0), b.in_float("rotate", 0.0)];
    for (name, v) in [("scale", 1.0), ("posX", 0.0), ("posY", 0.0), ("rotate", 0.0), ("amount", 1.0)] {
        s.add_uniform(Stage::Undeclared, name, UniformValue::F1(v));
    }
    // the shader has sampler uniforms
    s.define("HAS_TEXTURES", "");
    let shader = b.e.cgl.add_shader(s);
    Box::new(DrawImageV1 { amount, blend, image, image_alpha, alpha_src, remove_alpha, invert_alpha, next, flip, transform, tex_transform: false, shader })
}

impl Op for DrawImageV1 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if self.transform.contains(&p) {
            let [s, x, y, r] = self.transform.map(|p| e.num(p));
            if s != 1.0 || x != 0.0 || y != 0.0 || r != 0.0 {
                self.tex_transform = true;
                let sh = &mut e.cgl.shaders[self.shader];
                sh.set_uniform("scale", UniformValue::F1(s as f32));
                sh.set_uniform("posX", UniformValue::F1(x as f32));
                sh.set_uniform("posY", UniformValue::F1(y as f32));
                sh.set_uniform("rotate", UniformValue::F1(r as f32));
            }
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let image = e.texture(self.image);
        let alpha = e.texture(self.image_alpha);
        let amount = e.num(self.amount);
        {
            let defines = [
                ("INVERT_ALPHA", e.bool(self.invert_alpha)),
                ("REMOVE_ALPHA_SRC", e.bool(self.remove_alpha)),
                ("ALPHA_FROM_LUMINANCE", e.get(self.alpha_src).as_str() == "luminance"),
                ("TEX_FLIP_X", e.bool(self.flip[0])),
                ("TEX_FLIP_Y", e.bool(self.flip[1])),
                ("TEX_TRANSFORM", self.tex_transform),
                ("HAS_TEXTUREALPHA", alpha.is_some()),
            ];
            let mode = e.get(self.blend).as_str();
            let s = &mut e.cgl.shaders[self.shader];
            for (d, on) in defines {
                s.toggle_define(d, on);
            }
            blend_defines(s, &mode, false);
            s.set_uniform("amount", UniformValue::F1(amount as f32));
        }
        if let (Some(img), true) = (&image, amount > 0.0) {
            let Some(fx) = e.cgl.current_effect.clone() else { return };
            e.cgl.push_shader(self.shader);
            e.cgl.effect_bind();
            let src = fx.borrow().current_source();
            e.cgl.set_texture(0, src.tex);
            e.cgl.set_texture(1, img.tex);
            e.cgl.set_texture(2, alpha.as_ref().map(|t| t.tex).unwrap_or(0));
            e.cgl.effect_finish();
            e.cgl.pop_shader();
        }
        e.trigger(self.next);
    }
}

// ---------------------------------------------------------------------------------------------
// Ops.Gl.TextureEffects.DrawImage_v2

struct DrawImageV2 {
    blend: PortId,
    amount: PortId,
    image: PortId,
    remove_alpha: PortId,
    image_alpha: PortId,
    alpha_src: PortId,
    invert_alpha: PortId,
    aspect: PortId,
    axis: PortId,
    position: PortId,
    crop: PortId,
    next: PortId,
    flip: [PortId; 2],
    transform: PortId,
    tr: [PortId; 5], // Scale X, Scale Y, Position X, Position Y, Rotation
    clip: PortId,
    shader: ShaderId,
}

pub fn draw_image_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let blend = b.in_string("blendMode", "normal");
    let amount = b.in_float("amount", 1.0);
    let image = b.in_texture("image");
    let remove_alpha = b.in_bool("removeAlphaSrc", false);
    let image_alpha = b.in_texture("imageAlpha");
    let alpha_src = b.in_string("alphaSrc", "alpha channel");
    let invert_alpha = b.in_bool("invert alpha channel", false);
    let aspect = b.in_bool("Aspect Ratio", false);
    let axis = b.in_string("Stretch Axis", "X");
    let position = b.in_float("Position", 0.0);
    let crop = b.in_bool("Crop", false);
    let next = b.out_trigger("trigger");
    let mut s = Shader::new("drawimage", shader!("legacy/Ops.Gl.TextureEffects.DrawImage_v2/drawimage.vert"), shader!("legacy/Ops.Gl.TextureEffects.DrawImage_v2/drawimage.frag"));
    for (name, v) in [("tex", UniformValue::Tex(0)), ("image", UniformValue::Tex(1)), ("imageAlpha", UniformValue::Tex(2)), ("aspectTex", UniformValue::F1(1.0)), ("aspectPos", UniformValue::F1(0.0))] {
        s.add_uniform(Stage::Undeclared, name, v);
    }
    let flip = [b.in_bool("flip x", false), b.in_bool("flip y", false)];
    let transform = b.in_bool("Transform", false);
    let tr = [b.in_float("Scale X", 1.0), b.in_float("Scale Y", 1.0), b.in_float("Position X", 0.0), b.in_float("Position Y", 0.0), b.in_float("Rotation", 0.0)];
    let clip = b.in_bool("Clip Repeat", false);
    for name in ["scaleX", "scaleY", "posX", "posY", "rotate", "amount"] {
        s.add_uniform(Stage::Undeclared, name, UniformValue::F1(0.0));
    }
    s.define("HAS_TEXTURES", "");
    let shader = b.e.cgl.add_shader(s);
    Box::new(DrawImageV2 { blend, amount, image, remove_alpha, image_alpha, alpha_src, invert_alpha, aspect, axis, position, crop, next, flip, transform, tr, clip, shader })
}

impl Op for DrawImageV2 {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let Some(fx) = e.cgl.current_effect.clone() else { return };
        let image = e.texture(self.image);
        let alpha = e.texture(self.image_alpha);
        let amount = e.num(self.amount);
        {
            let axis = e.get(self.axis).as_str();
            let defines = [
                ("ASPECT_RATIO", e.bool(self.aspect)),
                ("ASPECT_CROP", e.bool(self.crop)),
                ("ASPECT_AXIS_X", axis == "X"),
                ("ASPECT_AXIS_Y", axis == "Y"),
                ("REMOVE_ALPHA_SRC", e.bool(self.remove_alpha)),
                ("INVERT_ALPHA", e.bool(self.invert_alpha)),
                ("CLIP_REPEAT", e.bool(self.clip)),
                ("TEX_TRANSFORM", e.bool(self.transform)),
                ("ALPHA_FROM_LUMINANCE", e.get(self.alpha_src).as_str() == "luminance"),
                // the op compares with "luminance_inv", which the select never offers
                ("TEX_FLIP_X", e.bool(self.flip[0])),
                ("TEX_FLIP_Y", e.bool(self.flip[1])),
                ("HAS_TEXTUREALPHA", alpha.is_some()),
            ];
            let mode = e.get(self.blend).as_str();
            let vals = self.tr.map(|p| e.num(p) as f32);
            let pos = e.num(self.position) as f32;
            let s = &mut e.cgl.shaders[self.shader];
            for (d, on) in defines {
                s.toggle_define(d, on);
            }
            blend_defines(s, &mode, false);
            for (name, v) in ["scaleX", "scaleY", "posX", "posY", "rotate"].iter().zip(vals) {
                s.set_uniform(name, UniformValue::F1(v));
            }
            s.set_uniform("aspectPos", UniformValue::F1(pos));
            s.set_uniform("amount", UniformValue::F1(amount as f32));
        }
        if let (Some(img), true) = (&image, amount > 0.0) {
            e.cgl.push_shader(self.shader);
            e.cgl.effect_bind();
            let src = fx.borrow().current_source();
            e.cgl.set_texture(0, src.tex);
            let aspect = 1.0 / (img.height as f64 / img.width as f64 * src.width as f64 / src.height as f64);
            e.cgl.shaders[self.shader].set_uniform("aspectTex", UniformValue::F1(aspect as f32));
            e.cgl.set_texture(1, img.tex);
            if let Some(a) = &alpha {
                e.cgl.set_texture(2, a.tex);
            }
            e.cgl.effect_finish();
            e.cgl.pop_shader();
        }
        e.trigger(self.next);
    }
}

// Ops.Gl.TextureEffects.DrawImage_v3: same op id, ports and shaders as Ops.Gl.ImageCompose.DrawImage_v3; the old
// version additionally does `Mask Src.set("alpha channel")` right after creating the port (before onChange is set).
pub fn draw_image_v3_texfx(b: &mut Builder) -> Box<dyn Op> {
    let op = crate::ops::gl::image_compose::compose::draw_image_v3(b);
    if let Some(p) = b.e.find_port(b.op, "Mask Src") {
        b.e.ports[p].value = Value::Str("alpha channel".into());
    }
    op
}

// Ops.Gl.TextureEffects.Levels (v1): Levels_v2 ports and uniforms, inline shader writing alpha 1
pub static LEVELS_V1: Spec = Spec {
    name: "",
    frag: shader!("legacy/Ops.Gl.TextureEffects.Levels/levels.frag"),
    ports: &[P::Trigger("Render"), P::Float("In Min", 0.0), P::Float("Midpoint", 0.5), P::Float("In Max", 1.0), P::Float("Out Min", 0.0), P::Float("Out Max", 1.0), P::OutTrigger("Next")],
    uniforms: &[U::F("inMin", "In Min"), U::F("midPoint", "Midpoint"), U::F("inMax", "In Max"), U::F("outMin", "Out Min"), U::F("outMax", "Out Max"), U::Tex("tex", 0)],
    textures: &[],
    blend: None,
    defines: |_, _| {},
    pre: no_pre,
};

// Ops.Gl.TextureEffects.Kaleidoscope (v1): Kaleidoscope_v2 without "Aspect Ratio"; inline shader
pub static KALEIDOSCOPE_V1: Spec = Spec {
    name: "",
    frag: shader!("legacy/Ops.Gl.TextureEffects.Kaleidoscope/kaleidoscope.frag"),
    ports: &[P::Trigger("Render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("Sides", 10.0), P::Float("Angle", 0.0), P::Float("Slide X", 0.0), P::Float("Slide Y", 0.0), P::Float("Center X", 0.5), P::Float("Center Y", 0.5), P::OutTrigger("Next")],
    uniforms: &[U::F("sides", "Sides"), U::F("angle", "Angle"), U::F("slidex", "Slide X"), U::F("slidey", "Slide Y"), U::F("centerX", "Center X"), U::F("centerY", "Center Y"), U::F("amount", "Amount"), U::Tex("tex", 0)],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |_, _| {},
    pre: no_pre,
};

// Ops.Gl.TextureEffects.PolarCoords (old op, exports only): no blending; "amount" is declared but never set
pub static POLAR_COORDS: Spec = Spec {
    name: "",
    frag: shader!("legacy/Ops.Gl.TextureEffects.PolarCoords/polarcoords.frag"),
    ports: &[P::Trigger("render"), P::Float("Radius Inner", 0.0), P::Float("Radius Outer", 1.0), P::Bool("Crop", false), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("inner", "Radius Inner"), U::F("outer", "Radius Outer")],
    textures: &[],
    blend: None,
    defines: |c, s| s.toggle_define("CROP_IMAGE", c.bool("Crop")),
    pre: no_pre,
};

// Ops.Gl.TextureEffects.CircleTexture_v2 (old op, exports only): size is set to 0.25 in the constructor
pub static CIRCLE_TEXTURE_V2: Spec = Spec {
    name: "textureeffect stripes",
    frag: shader!("legacy/Ops.Gl.TextureEffects.CircleTexture_v2/circle.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("size", 0.25), P::Float("Inner", 0.0), P::Float("Stretch", 0.0),
        P::Float("Pos X", 0.0), P::Float("Pos Y", 0.0), P::Str("fallOff", "Linear"), P::Float("fade Out", 0.0), P::Bool("warn overflow", true),
        P::Float("r", 1.0), P::Float("g", 1.0), P::Float("b", 1.0), P::Float("a", 1.0), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("amount", "Amount"), U::F("stretch", "Stretch"), U::F("size", "size"), U::F("fadeOut", "fade Out"), U::F("inner", "Inner"),
        U::Computed("aspect"), U::F("r", "r"), U::F("g", "g"), U::F("b", "b"), U::F("a", "a"), U::F("x", "Pos X"), U::F("y", "Pos Y"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        let f = c.str("fallOff");
        s.toggle_define("FALLOFF_LINEAR", f == "Linear");
        s.toggle_define("FALLOFF_SMOOTHSTEP", f == "SmoothStep");
        s.toggle_define("WARN_OVERFLOW", c.bool("warn overflow"));
    },
    // height / width of the source texture
    pre: |c, s| {
        s.set_uniform("aspect", UniformValue::F1(c.src.height as f32 / c.src.width as f32));
        true
    },
};

// Ops.Gl.TextureEffects.Noise.FBMNoise (old op, exports only): FBMNoise_v2 without the alpha mask
pub static FBM_NOISE_V1: Spec = Spec {
    name: "",
    frag: shader!("legacy/Ops.Gl.TextureEffects.Noise.FBMNoise/fbmnoise.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("r", 1.0), P::Float("g", 1.0), P::Float("b", 1.0), P::OutTrigger("trigger"),
        P::Float("scale", 2.0), P::Float("anim", 0.0), P::Float("scrollX", 9.0), P::Float("scrollY", 0.0), P::Float("repeat", 1.0), P::Float("aspect", 1.0),
        P::Bool("Layer 1", true), P::Bool("Layer 2", true), P::Bool("Layer 3", true), P::Bool("Layer 4", true), P::Bool("Tileable", false),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("scale", "scale"), U::F("anim", "anim"), U::F("scrollX", "scrollX"), U::F("scrollY", "scrollY"), U::F("repeat", "repeat"), U::Computed("aspect"),
        U::Bool("layer1", "Layer 1"), U::Bool("layer2", "Layer 2"), U::Bool("layer3", "Layer 3"), U::Bool("layer4", "Layer 4"), U::F3("color", ["r", "g", "b"]), U::F("amount", "Amount"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| s.toggle_define("DO_TILEABLE", c.bool("Tileable")),
    pre: |c, s| {
        s.set_uniform("aspect", UniformValue::F1(c.src.width as f32 / c.src.height as f32));
        true
    },
};

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.TextureEffects.CircleTexture_v2", |b| effect(b, &CIRCLE_TEXTURE_V2));
    r.insert("Ops.Gl.TextureEffects.Color", |b| effect(b, &COLOR_V1));
    r.insert("Ops.Gl.TextureEffects.DrawImage_v2", draw_image_v2);
    r.insert("Ops.Gl.TextureEffects.DrawImage_v3", draw_image_v3_texfx);
    r.insert("Ops.Gl.TextureEffects.DrawImage", draw_image_v1);
    r.insert("Ops.Gl.TextureEffects.FastBlur", fast_blur_v1);
    r.insert("Ops.Gl.TextureEffects.ImageCompose", image_compose_v1);
    r.insert("Ops.Gl.TextureEffects.Kaleidoscope", |b| effect(b, &KALEIDOSCOPE_V1));
    r.insert("Ops.Gl.TextureEffects.Levels", |b| effect(b, &LEVELS_V1));
    r.insert("Ops.Gl.TextureEffects.Noise.FBMNoise", |b| effect(b, &FBM_NOISE_V1));
    r.insert("Ops.Gl.TextureEffects.Pixelate", |b| effect(b, &PIXELATE_V1));
    r.insert("Ops.Gl.TextureEffects.PolarCoords", |b| effect(b, &POLAR_COORDS));
}
