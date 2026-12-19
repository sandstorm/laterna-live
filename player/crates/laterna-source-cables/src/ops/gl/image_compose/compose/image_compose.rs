//! Ops.Gl.ImageCompose.ImageCompose_v4

use std::cell::RefCell;
use std::rc::Rc;
use crate::cgl::{Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::gl::image_compose::effect::DEFAULT_VERT;
use crate::texture::{Filter, PixelFormat, Texture, TextureEffect, Wrap};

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

fn filter_or_linear(s: &str) -> Filter {
    match s { "nearest" => Filter::Nearest, "mipmap" => Filter::Mipmap, _ => Filter::Linear }
}

fn wrap_or_repeat(s: &str) -> Wrap {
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
        let tex = Texture::new(&e.cgl.gl, w, h, filter_or_linear(&e.get(self.filter).as_str()), wrap_or_repeat(&e.get(self.wrap).as_str()), PixelFormat::from_str(&e.get(self.format).as_str()), None);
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
        if t.width != w || t.height != h || t.filter != filter_or_linear(&e.get(self.filter).as_str()) || t.wrap != wrap_or_repeat(&e.get(self.wrap).as_str()) {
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
            let mut s = Shader::new("copytextureshader", DEFAULT_VERT, shader!("ops/Ops.Gl.ImageCompose.ImageCompose_v4/att_imgcomp.frag"));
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
