//! Render targets: Ops.Gl.RenderToTexture_v3 (with a CGL.Framebuffer2 port) and
//! Ops.Gl.Textures.CopyTexture_v3 (a one-pass texture effect).

use crate::cgl::{Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::gl::{self, Gl, GLuint};
use crate::glm;
use crate::texture::{Filter, PixelFormat, Texture, TextureEffect, Wrap};
use std::cell::RefCell;
use std::rc::Rc;

const DEFAULT_VERT: &str = include_str!("../../shaders/default.vert");

/// cgl.checkTextureSize
fn check_texture_size(x: f64) -> i32 {
    let x = if x == 0.0 || x.is_nan() { 1.0 } else { x };
    (x.floor() as i32).clamp(1, 16384)
}

// ---------------------------------------------------------------------------------------------
// CGL.Framebuffer2 (one colour buffer): renders into (multisampled) renderbuffers, blits them
// into the colour / depth textures at renderEnd.

pub struct Framebuffer2 {
    gl: Gl,
    /// _frameBuffer: the renderbuffer framebuffer that is drawn into
    pub fb: GLuint,
    tex_fb: GLuint,
    color_rb: GLuint,
    depth_rb: GLuint,
    pub color: Rc<Texture>,
    pub depth_tex: Option<Rc<Texture>>,
    pub width: i32,
    pub height: i32,
    samples: i32,
    format: PixelFormat,
    filter: Filter,
    wrap: Wrap,
    depth: bool,
    clear: bool,
}

impl Drop for Framebuffer2 {
    fn drop(&mut self) {
        self.delete_buffers();
    }
}

impl Framebuffer2 {
    pub fn new(g: &Gl, w: i32, h: i32, format: PixelFormat, samples: i32, filter: Filter, wrap: Wrap, depth: bool, clear: bool) -> Framebuffer2 {
        let mut max = 0;
        unsafe { (g.GetIntegerv)(gl::MAX_SAMPLES, &mut max) };
        let mut fb = Framebuffer2 {
            gl: *g,
            fb: 0,
            tex_fb: 0,
            color_rb: 0,
            depth_rb: 0,
            color: Texture::new(g, 8, 8, filter, wrap, format, None),
            depth_tex: None,
            width: 0,
            height: 0,
            samples: samples.min(max),
            format,
            filter,
            wrap,
            depth,
            clear,
        };
        if depth {
        }
        fb.set_size(w, h);
        fb
    }

    fn delete_buffers(&mut self) {
        let g = &self.gl;
        unsafe {
            if self.fb != 0 {
                (g.DeleteRenderbuffers)(1, &self.color_rb);
                if self.depth_rb != 0 {
                    (g.DeleteRenderbuffers)(1, &self.depth_rb);
                }
                (g.DeleteFramebuffers)(1, &self.fb);
                (g.DeleteFramebuffers)(1, &self.tex_fb);
            }
        }
        self.fb = 0;
        self.depth_rb = 0;
    }

    /// Framebuffer2.setSize: new renderbuffers and textures of the new size
    pub fn set_size(&mut self, w: i32, h: i32) {
        self.delete_buffers();
        self.width = w.max(1);
        self.height = h.max(1);
        let (w, h) = (self.width, self.height);
        let g = self.gl;
        self.color = Texture::resized(&g, w, h, self.filter, self.wrap, self.format, None);
        self.depth_tex = self.depth.then(|| Texture::resized(&g, w, h, Filter::Nearest, Wrap::ClampToEdge, PixelFormat::Depth32F, None));
        let internal = match self.format {
            PixelFormat::Rgba16F => gl::RGBA16F,
            PixelFormat::Rgba32F => gl::RGBA32F,
            _ => gl::RGBA8,
        };
        unsafe {
            (g.GenFramebuffers)(1, &mut self.fb);
            (g.GenFramebuffers)(1, &mut self.tex_fb);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, self.fb);
            (g.GenRenderbuffers)(1, &mut self.color_rb);
            (g.BindRenderbuffer)(gl::RENDERBUFFER, self.color_rb);
            if self.samples > 0 {
                (g.RenderbufferStorageMultisample)(gl::RENDERBUFFER, self.samples, internal, w, h);
            } else {
                (g.RenderbufferStorage)(gl::RENDERBUFFER, internal, w, h);
            }
            (g.FramebufferRenderbuffer)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::RENDERBUFFER, self.color_rb);

            (g.BindFramebuffer)(gl::FRAMEBUFFER, self.tex_fb);
            (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, self.color.tex, 0);
            if let Some(d) = &self.depth_tex {
                (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::DEPTH_ATTACHMENT, gl::TEXTURE_2D, d.tex, 0);
            }

            (g.BindFramebuffer)(gl::FRAMEBUFFER, self.fb);
            if self.depth {
                (g.GenRenderbuffers)(1, &mut self.depth_rb);
                (g.BindRenderbuffer)(gl::RENDERBUFFER, self.depth_rb);
                if self.samples > 0 {
                    (g.RenderbufferStorageMultisample)(gl::RENDERBUFFER, self.samples, gl::DEPTH_COMPONENT32F, w, h);
                } else {
                    (g.RenderbufferStorage)(gl::RENDERBUFFER, gl::DEPTH_COMPONENT32F, w, h);
                }
                (g.FramebufferRenderbuffer)(gl::FRAMEBUFFER, gl::DEPTH_ATTACHMENT, gl::RENDERBUFFER, self.depth_rb);
            }
            (g.BindFramebuffer)(gl::FRAMEBUFFER, 0);
            (g.BindRenderbuffer)(gl::RENDERBUFFER, 0);
        }
    }

    /// Framebuffer2.renderStart
    pub fn render_start(&self, e: &mut Engine) {
        e.cgl.push_model_matrix();
        e.cgl.push_framebuffer(self.fb);
        e.cgl.push_p_matrix();
        e.cgl.push_viewport(0, 0, self.width, self.height);
        if self.clear {
            e.cgl.clear(0.0, 0.0, 0.0, 0.0, true);
        }
    }

    /// Framebuffer2.renderEnd
    pub fn render_end(&self, e: &mut Engine) {
        e.cgl.pop_p_matrix();
        let g = &self.gl;
        unsafe {
            (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, self.fb);
            (g.BindFramebuffer)(gl::DRAW_FRAMEBUFFER, self.tex_fb);
            let (w, h) = (self.width, self.height);
            (g.BlitFramebuffer)(0, 0, w, h, 0, 0, w, h, gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT, gl::NEAREST as u32);
        }
        e.cgl.pop_framebuffer();
        e.cgl.pop_model_matrix();
        e.cgl.pop_viewport();
        if self.color.filter == Filter::Mipmap && self.format == PixelFormat::Rgba8 {
            self.color.update_mipmap();
            unsafe { (g.BindTexture)(gl::TEXTURE_2D, 0) };
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Ops.Gl.RenderToTexture_v3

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
            e.set_num(self.width, check_texture_size(cw) as f64);
            e.set_num(self.height, check_texture_size(ch) as f64);
        }
        let (w, h) = (e.num(self.width), e.num(self.height));
        let fb = self.fb.clone().unwrap();
        {
            let mut f = fb.borrow_mut();
            if f.width != check_texture_size(w) || f.height != check_texture_size(h) {
                f.set_size(check_texture_size(w), check_texture_size(h));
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

// ---------------------------------------------------------------------------------------------
// Ops.Gl.Textures.CopyTexture_v3

struct CopyTextureV3 {
    render: PortId,
    in_tex: PortId,
    in_mask: PortId,
    use_vp: PortId,
    width: PortId,
    height: PortId,
    filter: PortId,
    format: PortId,
    wrap: PortId,
    alpha_method: PortId,
    greyscale: PortId,
    invert: [PortId; 4],
    flip: [PortId; 2],
    trigger: PortId,
    tex_out: PortId,
    out_ratio: PortId,
    shader: ShaderId,
    effect: Option<Rc<RefCell<TextureEffect>>>,
    tex: Option<Rc<Texture>>,
    last_tex: Option<Rc<Texture>>,
    old_tex: Option<Rc<Texture>>,
    reinit: bool,
    sel_filter: Filter,
    sel_wrap: Wrap,
}

pub fn copy_texture_v3(b: &mut Builder) -> Box<dyn Op> {
    let render = b.in_trigger("render");
    let in_tex = b.in_texture("Texture");
    let in_mask = b.in_texture("Alpha Mask");
    let use_vp = b.in_bool("use original size", true);
    let width = b.in_float("width", 640.0);
    let height = b.in_float("height", 360.0);
    let filter = b.in_string("filter", "linear");
    let format = b.in_string("Pixel Format", "RGBA 8bit ubyte");
    b.in_string("Anisotropic", "0");
    let wrap = b.in_string("wrap", "clamp to edge");
    let alpha_method = b.in_string("Alpha Mask Source", "A");
    let greyscale = b.in_string("Convert Greyscale", "Off");
    let invert = [b.in_bool("Invert R", false), b.in_bool("Invert G", false), b.in_bool("Invert B", false), b.in_bool("Invert A", false)];
    let flip = [b.in_bool("Flip X", false), b.in_bool("Flip Y", false)];
    let trigger = b.out_trigger("trigger");
    let tex_out = b.out_texture("texture_out");
    let out_ratio = b.out_number("Aspect Ratio");
    for p in [alpha_method, greyscale, invert[0], invert[1], invert[2]] {
        b.hide(p);
    }
    let mut s = Shader::new("copytexture", DEFAULT_VERT, include_str!("../../shaders/ops/Ops.Gl.Textures.CopyTexture_v3/att_copytexture.frag"));
    s.add_uniform(Stage::Frag, "tex", UniformValue::Tex(0));
    s.add_uniform(Stage::Frag, "texMask", UniformValue::Tex(1));
    let shader = b.e.cgl.add_shader(s);
    Box::new(CopyTextureV3 {
        render, in_tex, in_mask, use_vp, width, height, filter, format, wrap, alpha_method, greyscale, invert, flip, trigger, tex_out, out_ratio, shader,
        effect: None,
        tex: None,
        last_tex: None,
        old_tex: None,
        reinit: true,
        sel_filter: Filter::Linear,
        sel_wrap: Wrap::ClampToEdge,
    })
}

fn same(a: &Option<Rc<Texture>>, b: &Option<Rc<Texture>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

impl CopyTextureV3 {
    /// the input texture, unless missing or the empty texture
    fn input(&self, e: &mut Engine) -> Option<Rc<Texture>> {
        let empty = e.cgl.empty_texture();
        e.texture(self.in_tex).filter(|t| !Rc::ptr_eq(t, &empty))
    }

    fn init_effect(&mut self, e: &mut Engine) {
        let format = PixelFormat::from_str(&e.get(self.format).as_str());
        let (w, h) = (e.num(self.width).floor() as i32, e.num(self.height).floor() as i32);
        // Texture.setSize: invalid sizes become DEFAULT_TEXTURE_SIZE
        let fix = |x: i32| if x <= 0 { 8 } else { x };
        let tex = Texture::new(&e.cgl.gl, fix(w), fix(h), self.sel_filter, self.sel_wrap, format, None);
        let mut effect = TextureEffect::new(&e.cgl.gl);
        effect.set_source_texture(tex.clone());
        self.effect = Some(Rc::new(RefCell::new(effect)));
        self.tex = Some(tex);
        self.reinit = false;
    }

    fn update_soon(&mut self, e: &mut Engine) {
        self.update_params(e);
        self.reinit = true;
        if !e.is_linked(self.render) || !e.is_linked(self.in_tex) {
            let empty = e.cgl.empty_texture();
            e.set_texture(self.tex_out, Some(empty));
        }
    }

    fn update_resolution(&mut self, e: &mut Engine) {
        if self.input(e).is_none() {
            return;
        }
        if self.effect.is_none() {
            self.init_effect(e);
        }
        let (w, h) = if e.bool(self.use_vp) {
            let t = self.input(e).unwrap();
            (t.width, t.height)
        } else {
            (e.num(self.width).floor() as i32, e.num(self.height).floor() as i32)
        };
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
            ("FLIPX", e.bool(self.flip[0])),
            ("FLIPY", e.bool(self.flip[1])),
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
        match e.get(self.wrap).as_str().as_str() {
            "repeat" => self.sel_wrap = Wrap::Repeat,
            "mirrored repeat" => self.sel_wrap = Wrap::MirroredRepeat,
            "clamp to edge" => self.sel_wrap = Wrap::ClampToEdge,
            _ => {}
        }
        match e.get(self.filter).as_str().as_str() {
            "nearest" => self.sel_filter = Filter::Nearest,
            "linear" => self.sel_filter = Filter::Linear,
            "mipmap" => self.sel_filter = Filter::Mipmap,
            _ => {}
        }
    }
}

impl Op for CopyTextureV3 {
    /// onLinkChanged of render / Texture (links exist only once the patch is loaded)
    fn patch_loaded(&mut self, e: &mut Engine) {
        if e.is_linked(self.render) || e.is_linked(self.in_tex) {
            self.update_soon(e);
        }
    }

    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.in_tex {
            let t = e.texture(self.in_tex);
            if !same(&self.old_tex, &t) {
                self.update_soon(e);
            }
            self.old_tex = t;
        } else if p == self.use_vp {
            self.update_resolution(e);
        } else if p == self.width || p == self.height {
            if !e.bool(self.use_vp) {
                self.update_soon(e);
            }
        } else if p != self.invert[3] {
            // flip, alpha mask source, anisotropic, greyscale, invert r/g/b, wrap, filter, pixel
            // format, mask (Invert A has no change handler in the JavaScript op)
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
        if self.effect.is_none() || self.reinit || !same(&self.last_tex, &Some(input.clone())) {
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
