//! Old op versions that public patches still use. Most are no longer in the cables checkout:
//! they were ported from the op code bundled in the corpus exports (the same code is kept in
//! conformance/legacy-ops for the reference runtime). Shaders of those ops live in
//! player/shaders/legacy/<op>/, copied unchanged from the exports.
//!
//! Ops.Gl.TextureEffects.Blur, Ops.Sequence and Ops.Gl.Matrix.Transform are identical to
//! current ops and are registered with those implementations (see mod.rs).

use super::framebuffer::Framebuffer2;
use super::imagecompose::{blend_defines, Spec, P, U};
use crate::cgl::{Geometry, Mesh, Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId, Value, MAX_CELLS};
use crate::gl;
use crate::glm::{self, DEG2RAD};
use crate::texture::{Filter, PixelFormat, Texture, TextureEffect, Wrap};
use std::cell::RefCell;
use std::rc::Rc;

const DEFAULT_VERT: &str = include_str!("../../shaders/default.vert");

macro_rules! legacy_shader {
    ($op:literal, $file:literal) => {
        include_str!(concat!("../../shaders/legacy/", $op, "/", $file))
    };
}

fn filter_of(s: &str, current: Filter) -> Filter {
    match s {
        "nearest" => Filter::Nearest,
        "linear" => Filter::Linear,
        "mipmap" => Filter::Mipmap,
        _ => current,
    }
}

fn wrap_of(s: &str, current: Wrap) -> Wrap {
    match s {
        "repeat" => Wrap::Repeat,
        "mirrored repeat" => Wrap::MirroredRepeat,
        "clamp to edge" => Wrap::ClampToEdge,
        _ => current,
    }
}

fn hdr_format(hdr: bool) -> PixelFormat {
    // isFloatingPointTexture: PFORMATSTR_RGBA32F
    if hdr { PixelFormat::Rgba32F } else { PixelFormat::Rgba8 }
}

fn same_tex(a: &Option<Rc<Texture>>, b: &Option<Rc<Texture>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

fn rebuild_mesh(e: &mut Engine, mesh: &mut Option<Mesh>, g: &Geometry) {
    // cables: `if (!mesh) mesh = new CGL.Mesh(..); else mesh.setGeom(geom)`
    let existed = mesh.is_some();
    if let Some(mut m) = mesh.take() {
        m.dispose(&e.cgl.gl);
    }
    *mesh = Some(if existed { Mesh::with_geom(&e.cgl.gl, g) } else { Mesh::new(&e.cgl.gl, g) });
    e.cgl.state.vao = 0;
}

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
// Ops.Gl.ImageCompose.ImageCompose_v2 (exports: Ops.Gl.TextureEffects.ImageCompose_v2)
// The effect starts on CGL.Texture.getBlackTexture (getEmptyTexture when Transparent); there is
// no background pass, so the first effect reads the 8x8 black/empty texture.

struct ImageComposeV2 {
    use_vp: PortId,
    width: PortId,
    height: PortId,
    filter: PortId,
    wrap: PortId,
    hdr: PortId,
    transparent: PortId,
    next: PortId,
    tex_out: PortId,
    out_ratio: PortId,
    effect: Option<Rc<RefCell<TextureEffect>>>,
    tex: Option<Rc<Texture>>,
    reinit: bool,
}

pub fn image_compose_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let use_vp = b.in_bool("Use viewport size", true);
    let width = b.in_float("Width", 640.0);
    let height = b.in_float("Height", 480.0);
    let filter = b.in_string("Filter", "linear");
    let wrap = b.in_string("Wrap", "repeat");
    let hdr = b.in_bool("HDR", false);
    let transparent = b.in_bool("Transparent", false);
    let next = b.out_trigger("Next");
    let tex_out = b.out_texture("texture_out");
    let out_ratio = b.out_number("Aspect Ratio");
    let empty = b.e.cgl.empty_texture();
    b.e.ports[tex_out].value = Value::Obj(empty);
    Box::new(ImageComposeV2 { use_vp, width, height, filter, wrap, hdr, transparent, next, tex_out, out_ratio, effect: None, tex: None, reinit: true })
}

impl ImageComposeV2 {
    fn init(&mut self, e: &mut Engine) {
        let fix = |x: f64| if x.ceil() <= 0.0 || x.is_nan() { 8 } else { x.ceil() as i32 };
        let (w, h) = (fix(e.num(self.width)), fix(e.num(self.height)));
        let filter = filter_of(&e.get(self.filter).as_str(), Filter::Linear);
        let wrap = wrap_of(&e.get(self.wrap).as_str(), Wrap::Repeat);
        let tex = Texture::new(&e.cgl.gl, w, h, filter, wrap, hdr_format(e.bool(self.hdr)), None);
        let mut fx = TextureEffect::new(&e.cgl.gl);
        fx.set_source_texture(tex.clone());
        self.effect = Some(Rc::new(RefCell::new(fx)));
        self.tex = Some(tex);
        let empty = e.cgl.empty_texture();
        e.set_texture(self.tex_out, Some(empty));
        self.reinit = false;
    }

    fn update_resolution(&mut self, e: &mut Engine) {
        if self.effect.is_none() {
            self.init(e);
        }
        let (w, h) = if e.bool(self.use_vp) {
            (e.cgl.viewport[2], e.cgl.viewport[3])
        } else {
            (e.num(self.width).ceil() as i32, e.num(self.height).ceil() as i32)
        };
        e.set_num(self.out_ratio, w as f64 / h as f64);
        let t = self.tex.clone().unwrap();
        if (w != t.width || h != t.height) && w != 0 && h != 0 {
            let tex = Texture::resized(&e.cgl.gl, w, h, t.filter, t.wrap, t.format, None);
            self.effect.as_ref().unwrap().borrow_mut().set_source_texture(tex.clone());
            self.tex = Some(tex.clone());
            let empty = e.cgl.empty_texture();
            e.set_texture(self.tex_out, Some(empty));
            e.set_texture(self.tex_out, Some(tex));
        }
    }
}

impl Op for ImageComposeV2 {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if p == self.filter || p == self.wrap || p == self.hdr {
            self.reinit = true;
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.effect.is_none() || self.reinit {
            self.init(e);
        }
        e.cgl.push_blend(false);
        self.update_resolution(e);
        let effect = self.effect.clone().unwrap();
        let old = e.cgl.current_effect.replace(effect.clone());
        let bg = if e.bool(self.transparent) { e.cgl.empty_texture() } else { e.cgl.black_texture() };
        {
            let mut fx = effect.borrow_mut();
            fx.set_source_texture(self.tex.clone().unwrap());
            fx.start(Some(bg));
        }
        let target = effect.borrow().current_target();
        e.cgl.effect_begin(target.width, target.height);
        e.trigger(self.next);
        let result = effect.borrow().current_source();
        e.set_texture(self.tex_out, Some(result));
        e.cgl.effect_end();
        e.cgl.pop_blend();
        e.cgl.current_effect = old;
    }
}

// ---------------------------------------------------------------------------------------------
// Ops.Gl.TextureEffects.Color and .Pixelate (old blend lib, uniforms declared by the shaders)

fn no_pre(_: &super::imagecompose::Ctx, _: &mut Shader) -> bool {
    true
}

pub static COLOR_V1: Spec = Spec {
    name: "textureeffect color",
    frag: legacy_shader!("Ops.Gl.TextureEffects.Color", "color.frag"),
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
    frag: legacy_shader!("Ops.Gl.TextureEffects.Pixelate", "pixelate.frag"),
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
    let mut s = Shader::new("", legacy_shader!("Ops.Gl.TextureEffects.FastBlur", "fastblur.vert"), legacy_shader!("Ops.Gl.TextureEffects.FastBlur", "fastblur.frag"));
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
        let t = e.limit("FastBlur amount", e.num(self.amount), super::imagecompose::MAX_PASSES);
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
    let mut s = Shader::new("drawimage", legacy_shader!("Ops.Gl.TextureEffects.DrawImage", "drawimage.vert"), legacy_shader!("Ops.Gl.TextureEffects.DrawImage", "drawimage.frag"));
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
    let mut s = Shader::new("drawimage", legacy_shader!("Ops.Gl.TextureEffects.DrawImage_v2", "drawimage.vert"), legacy_shader!("Ops.Gl.TextureEffects.DrawImage_v2", "drawimage.frag"));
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

// ---------------------------------------------------------------------------------------------
// Ops.Gl.Render2Texture

struct Render2Texture {
    use_vp: PortId,
    width: PortId,
    height: PortId,
    aspect: PortId,
    filter: PortId,
    wrap: PortId,
    msaa: PortId,
    trigger: PortId,
    tex: PortId,
    tex_depth: PortId,
    hdr: PortId,
    depth: PortId,
    clear: PortId,
    fb: Option<Framebuffer2>,
    reinit: bool,
}

pub fn render2texture(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let use_vp = b.in_bool("use viewport size", true);
    let width = b.in_float("texture width", 512.0);
    let height = b.in_float("texture height", 512.0);
    let aspect = b.in_bool("Auto Aspect", false);
    let filter = b.in_string("filter", "linear");
    let wrap = b.in_string("Wrap", "Repeat");
    let msaa = b.in_string("MSAA", "none");
    let trigger = b.out_trigger("trigger");
    let tex = b.out_texture("texture");
    let tex_depth = b.out_texture("textureDepth");
    let hdr = b.in_bool("HDR", false);
    let depth = b.in_bool("Depth", true);
    let clear = b.in_bool("Clear", true);
    let empty = b.e.cgl.empty_texture();
    b.e.ports[tex].value = Value::Obj(empty);
    Box::new(Render2Texture { use_vp, width, height, aspect, filter, wrap, msaa, trigger, tex, tex_depth, hdr, depth, clear, fb: None, reinit: true })
}

impl Op for Render2Texture {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if [self.hdr, self.depth, self.clear, self.filter, self.wrap, self.msaa].contains(&p) {
            self.reinit = true;
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.fb.is_none() || self.reinit {
            let wrap = match e.get(self.wrap).as_str().as_str() {
                "Clamp" => Wrap::ClampToEdge,
                "Mirror" => Wrap::MirroredRepeat,
                _ => Wrap::Repeat,
            };
            let filter = match e.get(self.filter).as_str().as_str() {
                "linear" => Filter::Linear,
                "mipmap" => Filter::Mipmap,
                _ => Filter::Nearest,
            };
            let samples = match e.get(self.msaa).as_str().as_str() {
                "none" => 0,
                "2x" => 2,
                "8x" => 8,
                _ => 4,
            };
            let fb = Framebuffer2::new(&e.cgl.gl, 8, 8, hdr_format(e.bool(self.hdr)), samples, filter, wrap, e.bool(self.depth), e.bool(self.clear));
            e.set_texture(self.tex_depth, fb.depth_tex.clone());
            self.fb = Some(fb);
            self.reinit = false;
        }
        if e.bool(self.use_vp) {
            let vp = e.cgl.viewport;
            e.set_num(self.width, vp[2] as f64);
            e.set_num(self.height, vp[3] as f64);
        }
        let (w, h) = (e.num(self.width).ceil(), e.num(self.height).ceil());
        let fb = self.fb.as_mut().unwrap();
        if fb.width as f64 != w || fb.height as f64 != h {
            fb.set_size(w.max(1.0) as i32, h.max(1.0) as i32);
        }
        let fb = self.fb.as_ref().unwrap();
        fb.render_start(e);
        if e.bool(self.aspect) {
            e.cgl.set_projection(glm::perspective(45.0, e.num(self.width) / e.num(self.height), 0.1, 1000.0));
        }
        e.trigger(self.trigger);
        fb.render_end(e);
        let color = fb.color.clone();
        let empty = e.cgl.empty_texture();
        e.set_texture(self.tex, Some(empty));
        e.set_texture(self.tex, Some(color));
    }
}

// ---------------------------------------------------------------------------------------------
// Ops.Gl.Meshes.FullscreenRectangle (v1)

struct FullscreenRectangleV1 {
    scale: PortId,
    flip: [PortId; 2], // Y, X
    texture: PortId,
    trigger: PortId,
    shader: ShaderId,
    mesh: Option<Mesh>,
    size: (i32, i32),
}

pub fn fullscreen_rectangle_v1(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let scale = b.in_string("Scale", "Fit");
    let flip = [b.in_bool("Flip Y", false), b.in_bool("Flip X", false)];
    let texture = b.in_texture("Texture");
    let trigger = b.out_trigger("trigger");
    let mut s = Shader::new("fullscreenrectangle", include_str!("../../shaders/ops/Ops.Gl.Meshes.FullscreenRectangle/att_shader.vert"), include_str!("../../shaders/ops/Ops.Gl.Meshes.FullscreenRectangle/att_shader.frag"));
    s.set_modules(&["MODULE_VERTEX_POSITION", "MODULE_COLOR", "MODULE_BEGIN_FRAG"]);
    s.add_uniform(Stage::Undeclared, "tex", UniformValue::Tex(0));
    s.add_uniform(Stage::Undeclared, "aspectTex", UniformValue::F1(0.0));
    let shader = b.e.cgl.add_shader(s);
    Box::new(FullscreenRectangleV1 { scale, flip, texture, trigger, shader, mesh: None, size: (0, 0) })
}

impl Op for FullscreenRectangleV1 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if self.flip.contains(&p) {
            // rebuildFlip: mesh = null
            if let Some(mut m) = self.mesh.take() {
                m.dispose(&e.cgl.gl);
            }
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let vp = e.cgl.viewport;
        let (w, h) = (vp[2], vp[3]);
        if self.mesh.is_none() || self.size != (w, h) {
            let (wf, hf) = (w as f32, h as f32);
            let mut tc = if e.bool(self.flip[0]) { vec![1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0] } else { vec![1.0, 1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0] };
            if e.bool(self.flip[1]) {
                tc[0] = 0.0;
                tc[2] = 1.0;
                tc[4] = 0.0;
                tc[6] = 1.0;
            }
            let g = Geometry {
                vertices: vec![wf, hf, 0.0, 0.0, hf, 0.0, wf, 0.0, 0.0, 0.0, 0.0, 0.0],
                tex_coords: tc,
                normals: [0.0, 0.0, 1.0].repeat(4),
                tangents: [-1.0, 0.0, 0.0].repeat(4),
                indices: vec![2, 1, 0, 3, 1, 2],
                ..Default::default()
            };
            rebuild_mesh(e, &mut self.mesh, &g);
            self.size = (w, h);
        }
        let tex = e.texture(self.texture);
        e.cgl.push_p_matrix();
        e.cgl.set_projection(glm::ortho(0.0, w as f64, h as f64, 0.0, -10.0, 1000.0));
        e.cgl.push_model_matrix();
        e.cgl.set_model(glm::identity());
        e.cgl.push_view_matrix();
        e.cgl.set_view(glm::identity());
        let fit = e.get(self.scale).as_str() == "Fit" && tex.is_some();
        if let (true, Some(t)) = (fit, &tex) {
            let rat = t.width as f64 / t.height as f64;
            let (mut hh, mut ww) = (h as f64, h as f64 * rat);
            if ww > w as f64 {
                hh = w as f64 * 1.0 / rat;
                ww = w as f64;
            }
            // gl.viewport truncates the float arguments
            e.cgl.push_viewport(((w as f64 - ww) / 2.0) as i32, ((h as f64 - hh) / 2.0) as i32, ww as i32, hh as i32);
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
        unsafe { (e.cgl.gl.Clear)(gl::DEPTH_BUFFER_BIT) };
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
// Ops.Gl.Meshes.Circle (v1)

struct CircleV1 {
    radius: PortId,
    inner: PortId,
    segments: PortId,
    percent: PortId,
    steps: PortId,
    invert_steps: PortId,
    mapping: PortId,
    spline: PortId,
    draw: PortId,
    trigger: PortId,
    geom_out: PortId,
    mesh: Option<Mesh>,
    dirty: bool,
}

pub fn circle_v1(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    Box::new(CircleV1 {
        radius: b.in_float("radius", 0.5),
        inner: b.in_float("innerRadius", 0.0),
        segments: b.in_float("segments", 40.0),
        percent: b.in_float("percent", 1.0),
        steps: b.in_float("steps", 0.0),
        invert_steps: b.in_bool("invertSteps", false),
        mapping: b.in_string("mapping", "flat"),
        spline: b.in_bool("Spline", false),
        draw: b.in_bool("Draw", true),
        trigger: b.out_trigger("trigger"),
        geom_out: b.out_object("geometry"),
        mesh: None,
        dirty: true,
    })
}

impl CircleV1 {
    fn calc(&mut self, e: &mut Engine) {
        let t = e.limit("Circle segments", e.num(self.segments).floor().max(3.0), MAX_CELLS);
        let radius = e.num(self.radius);
        let inner = e.num(self.inner);
        let perc = e.num(self.percent).max(0.0);
        let end = e.limit("Circle segments", t * perc, MAX_CELLS);
        let mapping = e.get(self.mapping).as_str();
        let mut faces: Vec<[f64; 3]> = vec![];
        let (mut tc, mut normals, mut tangents, mut bitangents) = (vec![], vec![], vec![], vec![]);
        let (mut u, mut f) = (0.0f64, 0.0f64); // old x, y
        let (mut c, mut m) = (0.0f64, 0.0f64); // old tex
        let (mut gx, mut dy) = (0.0f64, 0.0f64); // old inner x, y
        let mut p = 0.0f64; // old tex inner x
        let (mut v, mut h) = (0.0f64, 0.0f64);
        let (mut o, mut tt) = (0.0f64, 0.0f64);
        let to_f32 = |faces: &[[f64; 3]]| faces.iter().map(|v| v.map(|x| x as f32)).collect::<Vec<_>>();
        let mut g;
        if e.bool(self.spline) {
            let mut verts = vec![];
            let (mut px, mut py) = (0.0f64, 0.0f64);
            let mut l = 0.0;
            while l <= end {
                let s = 360.0 / t * l * DEG2RAD;
                let (cx, sy) = (s.cos() * radius, s.sin() * radius);
                if l > 0.0 {
                    verts.extend([px, py, 0.0]);
                }
                verts.extend([cx, sy, 0.0]);
                (px, py) = (cx, sy);
                l += 1.0;
            }
            g = Geometry::default();
            let n = verts.len() / 3;
            g.vertices = verts.iter().map(|&x| x as f32).collect();
            g.tex_coords = vec![0.0; n * 2];
            g.indices = (0..n as u32).collect();
        } else if inner <= 0.0 {
            let mut l = 0.0;
            while l <= end {
                let s = 360.0 / t * l * DEG2RAD;
                let (cx, sy) = (s.cos() * radius, s.sin() * radius);
                if mapping == "flat" {
                    o = (s.cos() + 1.0) / 2.0;
                    tt = 1.0 - (s.sin() + 1.0) / 2.0;
                    v = 0.5;
                    h = 0.5;
                } else if mapping == "round" {
                    o = 1.0 - l / t;
                    tt = 0.0;
                    v = o;
                    h = 1.0;
                }
                faces.extend([[cx, sy, 0.0], [u, f, 0.0], [0.0, 0.0, 0.0]]);
                tc.extend([o, tt, c, m, v, h]);
                normals.extend([0.0, 0.0, 1.0].repeat(3));
                tangents.extend([1.0, 0.0, 0.0].repeat(3));
                bitangents.extend([0.0, 1.0, 0.0].repeat(3));
                (c, m, u, f) = (o, tt, cx, sy);
                l += 1.0;
            }
            g = Geometry::from_faces(&to_f32(&faces));
            g.tex_coords = tc.iter().map(|&x| x as f32).collect();
        } else {
            let steps = e.num(self.steps);
            let step = steps.trunc(); // parseInt(steps, 10)
            let invert = e.bool(self.invert_steps);
            let mut count = 0.0f64;
            let mut l = 0.0;
            while l <= end {
                count += 1.0;
                let s = 360.0 / t * l * DEG2RAD;
                let (cx, sy) = (s.cos() * radius, s.sin() * radius);
                let (ix, iy) = (s.cos() * inner * radius, s.sin() * inner * radius);
                if mapping == "round" {
                    o = 1.0 - l / t;
                    tt = 0.0;
                    v = o;
                    h = 1.0;
                }
                // count % parseInt(steps): NaN when steps is 0 (and never === 0)
                let rem = if step == 0.0 { f64::NAN } else { count % step };
                if steps == 0.0 || (rem == 0.0 && !invert) || (rem != 0.0 && invert) {
                    faces.extend([[cx, sy, 0.0], [u, f, 0.0], [ix, iy, 0.0]]);
                    faces.extend([[ix, iy, 0.0], [u, f, 0.0], [gx, dy, 0.0]]);
                    tc.extend([o, 0.0, c, 0.0, v, 1.0, o, 1.0, c, 0.0, p, 1.0]);
                    normals.extend([0.0, 0.0, 1.0].repeat(6));
                    tangents.extend([1.0, 0.0, 0.0].repeat(6));
                    bitangents.extend([0.0, 1.0, 0.0].repeat(6));
                }
                (p, c, m, u, f, gx, dy) = (v, o, tt, cx, sy, ix, iy);
                let _ = (h, m);
                l += 1.0;
            }
            g = Geometry::from_faces(&to_f32(&faces));
            if mapping == "flat" { g.map_tex_coords_2d() } else { g.tex_coords = tc.iter().map(|&x| x as f32).collect() }
        }
        if !e.bool(self.spline) {
            g.normals = normals;
            g.tangents = tangents;
            g.bitangents = bitangents;
        }
        // geometry.set(null); geometry.set(geom): consumers see a new object on every rebuild
        e.set(self.geom_out, Value::Obj(Rc::new(g.clone())));
        if g.vertices.is_empty() {
            return; // the mesh is not rebuilt and the op stays dirty
        }
        rebuild_mesh(e, &mut self.mesh, &g);
        self.dirty = false;
    }
}

impl Op for CircleV1 {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if p != self.draw {
            self.dirty = true;
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        // checkOpNotInTextureEffect
        if e.cgl.current_effect.is_some() {
            return;
        }
        if self.dirty {
            self.calc(e);
        }
        let sid = e.cgl.current_shader();
        let prim = e.cgl.shaders[sid].prim;
        if e.bool(self.spline) {
            e.cgl.shaders[sid].prim = Some(gl::LINE_STRIP);
        }
        if let (Some(mesh), true) = (&self.mesh, e.bool(self.draw)) {
            e.cgl.draw(mesh);
        }
        e.trigger(self.trigger);
        e.cgl.shaders[sid].prim = prim;
    }
}

// ---------------------------------------------------------------------------------------------
// Ops.Gl.Meshes.Cube (v1)

struct CubeV1 {
    size: [PortId; 3], // width, height, length
    center: PortId,
    active: PortId,
    mapping: PortId,
    trigger: PortId,
    geom_out: PortId,
    mesh: Option<Mesh>,
    dirty: bool,
}

pub fn cube_v1(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let size = [b.in_float("width", 1.0), b.in_float("height", 1.0), b.in_float("length", 1.0)];
    Box::new(CubeV1 {
        size,
        center: b.in_bool("center", true),
        active: b.in_bool("Active", true),
        mapping: b.in_string("Mapping", "Default"),
        trigger: b.out_trigger("trigger"),
        geom_out: b.out_object("geometry"),
        mesh: None,
        dirty: true,
    })
}

impl CubeV1 {
    fn build(&mut self, e: &mut Engine) {
        let [w, hgt, len] = self.size.map(|p| e.num(p));
        // e/t: x, i/s: y (length), g/m: z (height), as in the op
        let (mut ee, mut t, mut i, mut s, mut gg, mut m) = (w, -w, len, -len, hgt, -hgt);
        if e.bool(self.center) {
            (ee, t, i, s, gg, m) = (ee * 0.5, t * 0.5, i * 0.5, s * 0.5, gg * 0.5, m * 0.5);
        } else {
            (t, s, m) = (0.0, 0.0, 0.0);
        }
        let mapping = e.get(self.mapping).as_str();
        let cube = mapping == "Cube" || mapping == "Cube Biased";
        let v: Vec<f64> = if cube {
            vec![t, s, gg, ee, s, gg, ee, i, gg, t, i, gg, t, s, m, ee, s, m, ee, i, m, t, i, m, t, i, m, ee, i, m, ee, i, gg, t, i, gg, t, s, m, ee, s, m, ee, s, gg, t, s, gg, ee, s, m, ee, s, gg, ee, i, gg, ee, i, m, t, s, m, t, s, gg, t, i, gg, t, i, m]
        } else {
            vec![t, s, gg, ee, s, gg, ee, i, gg, t, i, gg, t, s, m, t, i, m, ee, i, m, ee, s, m, t, i, m, t, i, gg, ee, i, gg, ee, i, m, t, s, m, ee, s, m, ee, s, gg, t, s, gg, ee, s, m, ee, i, m, ee, i, gg, ee, s, gg, t, s, m, t, s, gg, t, i, gg, t, i, m]
        };
        let tc: Vec<f64> = if cube {
            let (q, th) = (0.25, 1.0 / 3.0);
            let p = if mapping == "Cube Biased" { 0.01 } else { 0.0 };
            vec![
                q + p, 2.0 * th - p, 2.0 * q - p, 2.0 * th - p, 2.0 * q - p, th + p, q + p, th + p,
                4.0 * q - p, 2.0 * th - p, 3.0 * q + p, 2.0 * th - p, 3.0 * q + p, th + p, 4.0 * q - p, th + p,
                q + p, 0.0 + p, 2.0 * q - p, 0.0 + p, 2.0 * q - p, th - p, q + p, th - p,
                q + p, 2.0 * th + p, 2.0 * q - p, 2.0 * th + p, 2.0 * q - p, 3.0 * th - p, q + p, 3.0 * th - p,
                0.0 * q + p, th + p, q - p, th + p, q - p, 2.0 * th - p, 0.0 * q + p, 2.0 * th - p,
                2.0 * q + p, th + p, 3.0 * q - p, th + p, 3.0 * q - p, 2.0 * th - p, 2.0 * q + p, 2.0 * th - p,
            ]
        } else {
            vec![0., 1., 1., 1., 1., 0., 0., 0., 1., 1., 1., 0., 0., 0., 0., 1., 0., 0., 0., 1., 1., 1., 1., 0., 1., 0., 0., 0., 0., 1., 1., 1., 1., 1., 1., 0., 0., 0., 0., 1., 0., 1., 1., 1., 1., 0., 0., 0.]
        };
        let f32s = |v: &[f64]| v.iter().map(|&x| x as f32).collect::<Vec<f32>>();
        let g = Geometry {
            vertices: f32s(&v),
            tex_coords: f32s(&tc),
            normals: vec![0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0.],
            tangents: vec![-1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1.],
            bitangents: vec![0., -1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0.],
            indices: vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7, 8, 9, 10, 8, 10, 11, 12, 13, 14, 12, 14, 15, 16, 17, 18, 16, 18, 19, 20, 21, 22, 20, 22, 23],
        };
        rebuild_mesh(e, &mut self.mesh, &g);
        e.set(self.geom_out, Value::Obj(Rc::new(g)));
        self.dirty = false;
    }
}

impl Op for CubeV1 {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if p != self.active {
            self.dirty = true;
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.dirty {
            self.build(e);
        }
        if let (Some(mesh), true) = (&self.mesh, e.bool(self.active)) {
            e.cgl.draw(mesh);
        }
        e.trigger(self.trigger);
    }
}

// ---------------------------------------------------------------------------------------------
// Ops.Gl.Shader.BasicMaterial (v1)

struct BasicMaterialV1 {
    trigger: PortId,
    rgba: [PortId; 4],
    texture: PortId,
    opacity: PortId,
    colorize: PortId,
    billboard: PortId,
    alpha_tc: PortId,
    repeat_offset: [PortId; 4],
    shader: ShaderId,
}

pub fn basic_material_v1(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let trigger = b.out_trigger("trigger");
    b.out_object("shader");
    let mut s = Shader::new("BasicMaterial", include_str!("../../shaders/ops/Ops.Gl.Shader.BasicMaterial/att_shader.vert"), include_str!("../../shaders/ops/Ops.Gl.Shader.BasicMaterial/att_shader.frag"));
    s.set_modules(&["MODULE_VERTEX_POSITION", "MODULE_COLOR", "MODULE_BEGIN_FRAG"]);
    // default colour: Math.random() for r, g, b in port order
    let (r, g, bl) = (b.random(), b.random(), b.random());
    let rgba = [b.in_float("r", r), b.in_float("g", g), b.in_float("b", bl), b.in_float("a", 1.0)];
    for name in ["a", "b", "r", "g"] {
        s.add_uniform(Stage::Undeclared, name, UniformValue::F1(0.0));
    }
    let texture = b.in_texture("texture");
    let opacity = b.in_texture("textureOpacity");
    let colorize = b.in_bool("colorizeTexture", false);
    let billboard = b.in_bool("billboard", false);
    let alpha_tc = b.in_bool("Opacity TexCoords Transform", false);
    b.in_bool("preMultiplied alpha", false);
    let repeat_offset = [b.in_float("diffuseRepeatX", 1.0), b.in_float("diffuseRepeatY", 1.0), b.in_float("Tex Offset X", 0.0), b.in_float("Tex Offset Y", 0.0)];
    s.define("TEXTURE_REPEAT", "");
    for name in ["diffuseRepeatX", "diffuseRepeatY", "texOffsetX", "texOffsetY"] {
        s.add_uniform(Stage::Undeclared, name, UniformValue::F1(0.0));
    }
    let shader = b.e.cgl.add_shader(s);
    Box::new(BasicMaterialV1 { trigger, rgba, texture, opacity, colorize, billboard, alpha_tc, repeat_offset, shader })
}

impl Op for BasicMaterialV1 {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let [r, g, b, a] = self.rgba.map(|p| e.num(p) as f32);
        let t = self.repeat_offset.map(|p| e.num(p) as f32);
        let (tex, opac) = (e.texture(self.texture), e.texture(self.opacity));
        let defines = [
            ("HAS_TEXTURE_DIFFUSE", tex.is_some()),
            ("HAS_TEXTURE_OPACITY", opac.is_some()),
            // CGL.Shader defines HAS_TEXTURES while the shader has sampler uniforms (texDiffuse / texOpacity)
            ("HAS_TEXTURES", tex.is_some() || opac.is_some()),
            ("COLORIZE_TEXTURE", e.bool(self.colorize)),
            ("BILLBOARD", e.bool(self.billboard)),
            ("TRANSFORMALPHATEXCOORDS", e.bool(self.alpha_tc)),
        ];
        let s = &mut e.cgl.shaders[self.shader];
        for (name, v) in [("r", r), ("g", g), ("b", b), ("a", a), ("diffuseRepeatX", t[0]), ("diffuseRepeatY", t[1]), ("texOffsetX", t[2]), ("texOffsetY", t[3])] {
            s.set_uniform(name, UniformValue::F1(v));
        }
        for (d, on) in defines {
            s.toggle_define(d, on);
        }
        e.cgl.push_shader(self.shader);
        // shader.bindTextures()
        if let Some(t) = &tex {
            e.cgl.set_texture(0, t.tex);
        }
        if let Some(t) = &opac {
            e.cgl.set_texture(1, t.tex);
        }
        e.trigger(self.trigger);
        e.cgl.pop_shader();
    }
}

// ---------------------------------------------------------------------------------------------
// Ops.Gl.Textures.CopyTexture (v1; like CopyTexture_v3 without pixel format / flip ports)

struct CopyTextureV1 {
    render: PortId,
    in_tex: PortId,
    in_mask: PortId,
    use_vp: PortId,
    width: PortId,
    height: PortId,
    filter: PortId,
    wrap: PortId,
    hdr: PortId,
    alpha_method: PortId,
    greyscale: PortId,
    invert: [PortId; 4],
    trigger: PortId,
    tex_out: PortId,
    out_ratio: PortId,
    shader: ShaderId,
    effect: Option<Rc<RefCell<TextureEffect>>>,
    tex: Option<Rc<Texture>>,
    last_tex: Option<Rc<Texture>>,
    reinit: bool,
    sel_filter: Filter,
    sel_wrap: Wrap,
}

pub fn copy_texture_v1(b: &mut Builder) -> Box<dyn Op> {
    let render = b.in_trigger("render");
    let in_tex = b.in_texture("Texture");
    let in_mask = b.in_texture("Alpha Mask");
    let use_vp = b.in_bool("use original size", true);
    let width = b.in_float("width", 640.0);
    let height = b.in_float("height", 360.0);
    let filter = b.in_string("filter", "linear");
    let wrap = b.in_string("wrap", "clamp to edge");
    let hdr = b.in_bool("HDR", false);
    let alpha_method = b.in_string("Alpha Mask Source", "A");
    let greyscale = b.in_string("Convert Greyscale", "Off");
    let invert = [b.in_bool("Invert R", false), b.in_bool("Invert G", false), b.in_bool("Invert B", false), b.in_bool("Invert A", false)];
    let trigger = b.out_trigger("trigger");
    let tex_out = b.out_texture("texture_out");
    let out_ratio = b.out_number("Aspect Ratio");
    for p in [alpha_method, greyscale, invert[0], invert[1], invert[2]] {
        b.hide(p);
    }
    let mut s = Shader::new("copytexture", DEFAULT_VERT, include_str!("../../shaders/ops/Ops.Gl.Textures.CopyTexture/att_copytexture.frag"));
    s.add_uniform(Stage::Frag, "tex", UniformValue::Tex(0));
    s.add_uniform(Stage::Frag, "texMask", UniformValue::Tex(1));
    let shader = b.e.cgl.add_shader(s);
    Box::new(CopyTextureV1 {
        render, in_tex, in_mask, use_vp, width, height, filter, wrap, hdr, alpha_method, greyscale, invert, trigger, tex_out, out_ratio, shader,
        effect: None,
        tex: None,
        last_tex: None,
        reinit: true,
        sel_filter: Filter::Linear,
        sel_wrap: Wrap::ClampToEdge,
    })
}

impl CopyTextureV1 {
    fn input(&self, e: &mut Engine) -> Option<Rc<Texture>> {
        let empty = e.cgl.empty_texture();
        e.texture(self.in_tex).filter(|t| !Rc::ptr_eq(t, &empty))
    }

    fn init_effect(&mut self, e: &mut Engine) {
        let (w, h) = (e.num(self.width).floor() as i32, e.num(self.height).floor() as i32);
        let fix = |x: i32| if x <= 0 { 8 } else { x };
        let tex = Texture::new(&e.cgl.gl, fix(w), fix(h), self.sel_filter, self.sel_wrap, hdr_format(e.bool(self.hdr)), None);
        let mut effect = TextureEffect::new(&e.cgl.gl);
        effect.set_source_texture(tex.clone());
        self.effect = Some(Rc::new(RefCell::new(effect)));
        self.tex = Some(tex);
        self.reinit = false;
    }

    fn update_soon(&mut self, e: &mut Engine) {
        self.update_params(e);
        if !e.is_linked(self.render) {
            self.reinit = true;
        }
    }

    fn update_resolution(&mut self, e: &mut Engine) {
        let Some(input) = self.input(e) else { return };
        if self.effect.is_none() {
            self.init_effect(e);
        }
        let (w, h) = if e.bool(self.use_vp) { (input.width, input.height) } else { (e.num(self.width).floor() as i32, e.num(self.height).floor() as i32) };
        let tex = self.tex.clone().unwrap();
        if (w != tex.width || h != tex.height) && w != 0 && h != 0 {
            e.set_num(self.height, h as f64);
            e.set_num(self.width, w as f64);
            let tex = Texture::resized(&e.cgl.gl, w, h, self.sel_filter, tex.wrap, tex.format, None);
            e.set_num(self.out_ratio, w as f64 / h as f64);
            self.effect.as_ref().unwrap().borrow_mut().set_source_texture(tex.clone());
            self.tex = Some(tex);
        }
    }

    fn update_params(&mut self, e: &mut Engine) {
        let grey = e.get(self.greyscale).as_str();
        let alpha = e.get(self.alpha_method).as_str();
        let defines = [
            ("TEX_MASK", e.bool(self.in_mask)),
            ("GREY_R", grey == "R"),
            ("GREY_G", grey == "G"),
            ("GREY_B", grey == "B"),
            ("GREY_A", grey == "A"),
            ("GREY_LUMI", grey == "Luminance"),
            ("ALPHA_1", alpha == "1"),
            ("ALPHA_A", alpha == "A"),
            ("INVERT_R", e.bool(self.invert[0])),
            ("INVERT_G", e.bool(self.invert[1])),
            ("INVERT_B", e.bool(self.invert[2])),
            ("INVERT_A", e.bool(self.invert[3])),
        ];
        let s = &mut e.cgl.shaders[self.shader];
        for (name, on) in defines {
            s.toggle_define(name, on);
        }
        self.sel_wrap = wrap_of(&e.get(self.wrap).as_str(), self.sel_wrap);
        self.sel_filter = filter_of(&e.get(self.filter).as_str(), self.sel_filter);
        if let Some(t) = &self.tex {
            if t.width != e.num(self.width).floor() as i32 || t.height != e.num(self.height).floor() as i32 || t.wrap != self.sel_wrap || (t.format == PixelFormat::Rgba32F) != e.bool(self.hdr) {
                self.reinit = true;
            }
        }
    }
}

impl Op for CopyTextureV1 {
    fn patch_loaded(&mut self, e: &mut Engine) {
        if e.is_linked(self.render) || e.is_linked(self.in_tex) {
            self.update_soon(e);
        }
    }

    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.use_vp {
            self.update_resolution(e);
        } else if p == self.width || p == self.height {
            if !e.bool(self.use_vp) {
                self.update_soon(e);
            }
        } else if p != self.invert[3] {
            self.update_soon(e);
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let Some(input) = self.input(e) else {
            let empty = e.cgl.empty_texture();
            e.set_texture(self.tex_out, Some(empty));
            self.last_tex = None;
            e.trigger(self.trigger);
            return;
        };
        if self.effect.is_none() || self.reinit || !same_tex(&self.last_tex, &Some(input.clone())) {
            self.init_effect(e);
        }
        self.update_resolution(e);
        self.last_tex = Some(input.clone());

        let effect = self.effect.clone().unwrap();
        let old = e.cgl.current_effect.replace(effect.clone());
        {
            let mut fx = effect.borrow_mut();
            fx.set_source_texture(self.tex.clone().unwrap());
            fx.start(None);
        }
        let target = effect.borrow().current_target();
        e.cgl.effect_begin(target.width, target.height);
        e.cgl.push_shader(self.shader);
        e.cgl.effect_bind();
        e.cgl.set_texture(0, input.tex);
        if let Some(mask) = e.texture(self.in_mask) {
            e.cgl.set_texture(1, mask.tex);
        }
        e.cgl.push_blend(false);
        e.cgl.effect_finish();
        e.cgl.pop_shader();
        e.cgl.pop_blend();
        let result = effect.borrow().current_source();
        e.set_texture(self.tex_out, Some(result));
        e.cgl.effect_end();
        e.cgl.current_effect = old;
        let empty = e.cgl.empty_texture();
        e.cgl.set_texture(0, empty.tex);
        e.trigger(self.trigger);
    }
}

// --- compat ----------------------------------------------------------------------------------
// Ops.Gl.TextureEffects.ChromaticAberration / Ops.Gl.ImageCompose.ChromaticAberration (v1):
// the export's code and shader are identical to the checkout's ImageCompose v1. It differs from
// _v2 only by the old blend library (cgl_blend instead of cgl_blendPixel).

pub static CHROMATIC_ABERRATION_V1: Spec = Spec {
    name: "chromatic",
    frag: include_str!("../../shaders/ops/Ops.Gl.ImageCompose.ChromaticAberration/att_chromatic.frag"),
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

// Ops.Gl.TextureEffects.Noise.GlitchNoise / Ops.Gl.ImageCompose.Noise.GlitchNoise (v1): identical
// code and shader. Unlike _v2: Seed defaults to 0.5, no alpha mask port, old blend library.

pub static GLITCH_NOISE_V1: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Noise.GlitchNoise",
    frag: include_str!("../../shaders/ops/Ops.Gl.ImageCompose.Noise.GlitchNoise/att_glitchnoise.frag"),
    ports: &[
        P::Trigger("render"), P::Float("Amount", 1.0), P::Blend("Blend Mode"), P::Float("Seed", 0.5), P::Float("frequency", 1.0),
        P::Float("strength", 8.0), P::Float("Block size small x", 24.0), P::Float("Block size small y", 9.0), P::Float("Block size large x", 8.0),
        P::Float("Block size large y", 4.0), P::Float("Scroll X", 0.0), P::Float("Scroll Y", 0.0), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("amount", "Amount"), U::F("time", "Seed"), U::F("frequency", "frequency"), U::F("strength", "strength"),
        U::F("blockSizeA", "Block size small x"), U::F("blockSizeB", "Block size small y"), U::F("blockSizeC", "Block size large x"),
        U::F("blockSizeD", "Block size large y"), U::F("scrollX", "Scroll X"), U::F("scrollY", "Scroll Y"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |_, _| {},
    pre: no_pre,
};

// Ops.Gl.Meshes.CablesLogo (v1): same geometry as Ops.Graphics.Meshes.CablesLogo, but built in
// the constructor and again on every Scale change (so the geometry output is set before the
// first frame), drawn with the current shader.

struct CablesLogoV1 {
    scale: PortId,
    draw: PortId,
    trigger: PortId,
    geom_out: PortId,
    mesh: Option<Mesh>,
}

pub fn cables_logo_v1(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let mut op = CablesLogoV1 {
        scale: b.in_float("Scale", 1.0),
        draw: b.in_bool("Draw", true),
        trigger: b.out_trigger("trigger"),
        geom_out: b.out_object("Geometry"),
        mesh: None,
    };
    op.build(b.e);
    Box::new(op)
}

impl CablesLogoV1 {
    fn build(&mut self, e: &mut Engine) {
        let g = super::meshes::cables_logo_geometry(e.num(self.scale));
        // i.set(null); i.set(u)
        e.set(self.geom_out, Value::Obj(Rc::new(g.clone())));
        rebuild_mesh(e, &mut self.mesh, &g);
    }
}

impl Op for CablesLogoV1 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.scale {
            self.build(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if let (Some(mesh), true) = (&self.mesh, e.bool(self.draw)) {
            e.cgl.draw(mesh);
        }
        e.trigger(self.trigger);
    }
}

// --- te ---
// Ops.Gl.TextureEffects.DrawImage_v3: same op id, ports and shaders as Ops.Gl.ImageCompose.DrawImage_v3; the old
// version additionally does `Mask Src.set("alpha channel")` right after creating the port (before onChange is set).
pub fn draw_image_v3_texfx(b: &mut Builder) -> Box<dyn Op> {
    let op = super::imagecompose::draw_image_v3(b);
    if let Some(p) = b.e.find_port(b.op, "Mask Src") {
        b.e.ports[p].value = Value::Str("alpha channel".into());
    }
    op
}

// Ops.Gl.TextureEffects.Levels (v1): Levels_v2 ports and uniforms, inline shader writing alpha 1
pub static LEVELS_V1: Spec = Spec {
    name: "",
    frag: legacy_shader!("Ops.Gl.TextureEffects.Levels", "levels.frag"),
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
    frag: legacy_shader!("Ops.Gl.TextureEffects.Kaleidoscope", "kaleidoscope.frag"),
    ports: &[P::Trigger("Render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("Sides", 10.0), P::Float("Angle", 0.0), P::Float("Slide X", 0.0), P::Float("Slide Y", 0.0), P::Float("Center X", 0.5), P::Float("Center Y", 0.5), P::OutTrigger("Next")],
    uniforms: &[U::F("sides", "Sides"), U::F("angle", "Angle"), U::F("slidex", "Slide X"), U::F("slidey", "Slide Y"), U::F("centerX", "Center X"), U::F("centerY", "Center Y"), U::F("amount", "Amount"), U::Tex("tex", 0)],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |_, _| {},
    pre: no_pre,
};

// ---------------------------------------------------------------------------------------------
// Ops.Gl.AspectRatio (old op, in exports only): letterboxes the viewport to an aspect ratio and
// sets a 45° (radians, as cables passes it) perspective for the children.

const ASPECT_RATIOS: [(&str, f64); 10] = [
    ("1:2", 1.0 / 2.0), ("1", 1.0), ("5:4", 5.0 / 4.0), ("4:3", 4.0 / 3.0), ("3:2", 3.0 / 2.0), ("11:8", 11.0 / 8.0),
    ("16:9", 16.0 / 9.0), ("2:1", 2.0), ("21:9", 21.0 / 9.0), ("custom", 0.0),
];

struct AspectRatio {
    trigger: PortId,
    out_w: PortId,
    out_h: PortId,
    ratio: PortId,
    custom: PortId,
    use_vp: PortId,
    tex_w: PortId,
    tex_h: PortId,
    aspect: f64,
}

pub fn aspect_ratio(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let mut op = AspectRatio {
        trigger: b.out_trigger("trigger"),
        out_w: b.out_number("Width"),
        out_h: b.out_number("Height"),
        ratio: b.in_string("Aspect Ratio", "1:2"),
        custom: b.in_float("Custom", 1.777777),
        use_vp: b.in_bool("use viewport size", true),
        tex_w: b.in_float("texture width", 512.0),
        tex_h: b.in_float("texture height", 512.0),
        aspect: 1.0,
    };
    op.update_ratio(b.e);
    Box::new(op)
}

impl AspectRatio {
    fn update_ratio(&mut self, e: &Engine) {
        let sel = e.get(self.ratio).as_str();
        if sel == "custom" {
            self.aspect = e.num(self.custom).abs();
        } else if let Some((_, v)) = ASPECT_RATIOS.iter().find(|(t, _)| *t == sel) {
            self.aspect = *v;
        }
    }
}

impl Op for AspectRatio {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.ratio || p == self.custom {
            self.update_ratio(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let (mut cw, mut ch) = (e.cgl.width as f64, e.cgl.height as f64);
        if !e.bool(self.use_vp) {
            cw = e.num(self.tex_w);
            ch = e.num(self.tex_h);
        }
        let h = self.aspect;
        let (mut w, mut vh) = (ch * h, ch);
        let (mut x, mut y) = (0.0, 0.0);
        if w > cw {
            w = cw;
            vh = cw / h;
        }
        if w < cw {
            x = (cw - w) / 2.0;
        }
        if vh < ch {
            y = (ch - vh) / 2.0;
        }
        let (w, vh, x, y) = (w.ceil(), vh.ceil(), x.ceil(), y.ceil());
        e.set_num(self.out_w, w);
        e.set_num(self.out_h, vh);
        e.cgl.push_viewport(x as i32, y as i32, w as i32, vh as i32);
        e.cgl.set_projection(glm::perspective(45.0, h, 0.1, 1100.0));
        e.trigger(self.trigger);
        e.cgl.pop_viewport();
    }
}

// Ops.Gl.TextureEffects.PolarCoords (old op, exports only): no blending; "amount" is declared but never set
pub static POLAR_COORDS: Spec = Spec {
    name: "",
    frag: legacy_shader!("Ops.Gl.TextureEffects.PolarCoords", "polarcoords.frag"),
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
    frag: legacy_shader!("Ops.Gl.TextureEffects.CircleTexture_v2", "circle.frag"),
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
    frag: legacy_shader!("Ops.Gl.TextureEffects.Noise.FBMNoise", "fbmnoise.frag"),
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
