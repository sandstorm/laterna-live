//! Ops.Gl.ImageCompose.ImageCompose_v2 (exports: Ops.Gl.TextureEffects.ImageCompose_v2)
//! The effect starts on CGL.Texture.getBlackTexture (getEmptyTexture when Transparent); there is
//! no background pass, so the first effect reads the 8x8 black/empty texture.

use std::cell::RefCell;
use std::rc::Rc;
use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::gl::textures::texture::{filter_of, hdr_format, wrap_of};
use crate::texture::{Filter, Texture, TextureEffect, Wrap};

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
