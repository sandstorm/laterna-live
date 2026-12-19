use std::cell::RefCell;
use std::rc::Rc;
use crate::cgl::{Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::gl::image_compose::effect::DEFAULT_VERT;
use crate::ops::gl::textures::texture::{filter_of, hdr_format, wrap_of};
use crate::texture::{Filter, Texture, TextureEffect, Wrap};
use laterna_base_gl as gl;

/// gl.blendFunc(SRC_ALPHA, ONE_MINUS_SRC_ALPHA): the same factors for colour and alpha
fn blend_func_src_alpha(e: &Engine) {
    let g = &e.cgl.gl;
    unsafe { (g.BlendFuncSeparate)(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA, gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA) };
}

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
