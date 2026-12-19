//! Ops.Gl.RenderToTexture_v3

use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::gl::framebuffer::Framebuffer2;
use crate::texture::{Filter, PixelFormat, Wrap};
use crate::glm;
use laterna_base_gl as gl;
use std::cell::RefCell;
use std::rc::Rc;

struct RenderToTextureV3 {
    size: PortId,
    width: PortId,
    height: PortId,
    aspect: PortId,
    filter: PortId,
    wrap: PortId,
    msaa: PortId,
    trigger: PortId,
    tex: PortId,
    tex_depth: PortId,
    out_fb: PortId,
    format: PortId,
    depth: PortId,
    in_depth: PortId,
    clear: PortId,
    fb: Option<Rc<RefCell<Framebuffer2>>>,
    reinit: bool,
}

pub fn render_to_texture_v3(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let size = b.in_string("Size", "Canvas");
    let width = b.in_float("texture width", 512.0);
    let height = b.in_float("texture height", 512.0);
    let aspect = b.in_bool("Auto Aspect", true);
    let filter = b.in_string("filter", "linear");
    let wrap = b.in_string("Wrap", "Repeat");
    let msaa = b.in_string("MSAA", "none");
    Box::new(RenderToTextureV3 {
        size, width, height, aspect, filter, wrap, msaa,
        trigger: b.out_trigger("trigger"),
        tex: b.out_texture("texture"),
        tex_depth: b.out_texture("textureDepth"),
        out_fb: b.out_object("Framebuffer"),
        format: b.in_string("Pixel Format", "RGBA 8bit ubyte"),
        depth: b.in_bool("Depth", true),
        in_depth: b.in_object("Depth Buffer"),
        clear: b.in_bool("Clear", true),
        fb: None,
        reinit: true,
    })
}

impl RenderToTextureV3 {
    fn init_fb(&mut self, e: &mut Engine) {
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
        let format = PixelFormat::from_str(&e.get(self.format).as_str());
        let fb = Framebuffer2::new(&e.cgl.gl, 8, 8, format, samples, filter, wrap, e.bool(self.depth), e.bool(self.clear));
        let fb = Rc::new(RefCell::new(fb));
        e.set(self.out_fb, Value::Obj(fb.clone()));
        let depth = fb.borrow().depth_tex.clone();
        e.set_texture(self.tex_depth, depth);
        self.fb = Some(fb);
        self.reinit = false;
    }
}

impl Op for RenderToTextureV3 {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if p == self.format || p == self.depth || p == self.clear || p == self.filter || p == self.wrap || p == self.msaa {
            self.reinit = true;
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.fb.is_none() || self.reinit {
            self.init_fb(e);
        }
        let mut set_aspect = e.bool(self.aspect);
        if e.get(self.size).as_str() == "Canvas" {
            set_aspect = true;
            let (cw, ch) = (e.cgl.width as f64, e.cgl.height as f64);
            e.set_num(self.width, e.cgl.check_texture_size(cw) as f64);
            e.set_num(self.height, e.cgl.check_texture_size(ch) as f64);
        }
        let (w, h) = (e.num(self.width), e.num(self.height));
        let fb = self.fb.clone().unwrap();
        {
            let mut f = fb.borrow_mut();
            if f.width != e.cgl.check_texture_size(w) || f.height != e.cgl.check_texture_size(h) {
                f.set_size(e.cgl.check_texture_size(w), e.cgl.check_texture_size(h));
            }
        }
        fb.borrow().render_start(e);

        let src_depth = match e.get(self.in_depth) {
            Value::Obj(o) => o.clone().downcast::<RefCell<Framebuffer2>>().ok().map(|f| f.borrow().fb),
            _ => None,
        };
        if let Some(src) = src_depth {
            let g = &e.cgl.gl;
            unsafe {
                (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, src);
                (g.BlitFramebuffer)(0, 0, w as i32, h as i32, 0, 0, w as i32, h as i32, gl::DEPTH_BUFFER_BIT, gl::NEAREST as u32);
            }
        }

        e.cgl.push_viewport(0, 0, w as i32, h as i32);
        if set_aspect {
            e.cgl.set_projection(glm::perspective(45.0, w / h, 0.1, 1000.0));
        }
        e.trigger(self.trigger);
        fb.borrow().render_end(e);
        e.cgl.pop_viewport();

        let (color, depth) = {
            let f = fb.borrow();
            (f.color.clone(), f.depth_tex.clone())
        };
        e.set_texture(self.tex_depth, depth);
        e.set_texture(self.tex, Some(color));
    }
}
