//! Ops.Gl.Textures.CopyTexture*, SwitchTextures_v2 and Ops.Gl.TextureColorPick.

use crate::cgl::{Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::Registry;
use crate::ops::gl::image_compose::effect::DEFAULT_VERT;
use crate::ops::gl::textures::texture::{filter_of, hdr_format, wrap_of};
use crate::texture::{Filter, PixelFormat, Texture, TextureEffect, Wrap};
use std::cell::RefCell;
use std::rc::Rc;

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
    let mut s = Shader::new("copytexture", DEFAULT_VERT, shader!("ops/Ops.Gl.Textures.CopyTexture_v3/att_copytexture.frag"));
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

fn same_tex(a: &Option<Rc<Texture>>, b: &Option<Rc<Texture>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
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
    let mut s = Shader::new("copytexture", DEFAULT_VERT, shader!("ops/Ops.Gl.Textures.CopyTexture/att_copytexture.frag"));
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

// Ops.Gl.TextureColorPick ----------------------------------------------------------------------------

/// CGL.PixelReader reads into a PBO behind a fence; the callback (setting the outputs) runs once the
/// fence has passed, after the frame. Here: read at once, deliver before the next frame.
struct TextureColorPick {
    coords: PortId,
    x: PortId,
    y: PortId,
    tex: PortId,
    active: PortId,
    trigger: PortId,
    out: [PortId; 4],
    fb: u32,
    pending: Option<[f64; 4]>,
}

pub fn texture_color_pick(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("update");
    let coords = b.in_string("Coordinates", "Pixel");
    let x = b.in_float("X", 0.0);
    let y = b.in_float("Y", 0.0);
    let tex = b.in_texture("texture");
    let active = b.in_bool("Active", true);
    let trigger = b.out_trigger("trigger");
    let out = [b.out_number("Red"), b.out_number("Green"), b.out_number("Blue"), b.out_number("Alpha")];
    b.before_frame();
    Box::new(TextureColorPick { coords, x, y, tex, active, trigger, out, fb: 0, pending: None })
}

impl Op for TextureColorPick {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if !e.bool(self.active) {
            return;
        }
        let Some(t) = e.texture(self.tex) else { return };
        // a read whose fence has not passed yet blocks new reads
        if self.pending.is_none() {
            let (mut x, mut y) = (e.num(self.x), e.num(self.y));
            if e.get(self.coords).as_str() == "0-1" {
                x = (t.width as f64).min(t.width as f64 * x);
                y = (t.height as f64).min(t.height as f64 * y);
            }
            // ToInt32 (WebGL's GLint conversion)
            let (x, y) = (if x.is_finite() { x.trunc() as i32 } else { 0 }, if y.is_finite() { y.trunc() as i32 } else { 0 });
            let float = !matches!(t.format, crate::texture::PixelFormat::Rgba8);
            let mut px = [0.0f64; 4];
            if x >= 0 && y >= 0 && x < t.width && y < t.height {
                let g = &e.cgl.gl;
                unsafe {
                    if self.fb == 0 {
                        (g.GenFramebuffers)(1, &mut self.fb);
                    }
                    (g.BindFramebuffer)(laterna_base_gl::FRAMEBUFFER, self.fb);
                    (g.FramebufferTexture2D)(laterna_base_gl::FRAMEBUFFER, laterna_base_gl::COLOR_ATTACHMENT0, laterna_base_gl::TEXTURE_2D, t.tex, 0);
                    if float {
                        let mut f = [0f32; 4];
                        (g.ReadPixels)(x, y, 1, 1, laterna_base_gl::RGBA, laterna_base_gl::FLOAT, f.as_mut_ptr() as *mut _);
                        px = f.map(|v| v as f64);
                    } else {
                        let mut u = [0u8; 4];
                        (g.ReadPixels)(x, y, 1, 1, laterna_base_gl::RGBA, laterna_base_gl::UNSIGNED_BYTE, u.as_mut_ptr() as *mut _);
                        px = u.map(|v| v as f64 / 255.0);
                    }
                }
                e.cgl.rebind_framebuffer();
            }
            self.pending = Some(px);
        }
        e.trigger(self.trigger);
    }
    fn before_frame(&mut self, e: &mut Engine, _now: f64) {
        if let Some(px) = self.pending.take() {
            for k in 0..4 {
                e.set_num(self.out[k], px[k]);
            }
        }
    }
}

// Ops.Gl.Textures.SwitchTextures_v2 --------------------------------------------------------------
// The default texture is the empty (transparent) texture; the opaque temp texture used when
// "Default Texture Transparent" is off is not ported and falls back to the empty texture too.

struct SwitchTexturesV2 {
    num: PortId,
    next: PortId,
    out: PortId,
    textures: Vec<PortId>,
    last_index: i64,
}

pub fn switch_textures_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exec");
    let num = b.in_float("num", 0.0);
    b.in_bool("Default Texture Transparent", true);
    let next = b.out_trigger("Next");
    let out = b.out_texture("texture");
    let textures = (0..16).map(|i| b.in_texture(&format!("texture{i}"))).collect();
    Box::new(SwitchTexturesV2 { num, next, out, textures, last_index: -1 })
}

impl SwitchTexturesV2 {
    fn update(&mut self, e: &mut Engine, force: bool) {
        let n = e.num(self.num);
        let mut index = if n.is_finite() { n.trunc() as i64 } else { 0 };
        if !force && index == self.last_index {
            return;
        }
        if index < 0 || index > self.textures.len() as i64 - 1 {
            index = 0;
        }
        let tex = e.texture(self.textures[index as usize]).unwrap_or_else(|| e.cgl.empty_texture());
        e.set_texture(self.out, Some(tex));
        self.last_index = index;
    }
}

impl Op for SwitchTexturesV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        // texture ports and "Default Texture Transparent" force an update; num only acts on exec
        if p != self.num {
            self.update(e, true);
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        self.update(e, false);
        e.trigger(self.next);
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.TextureColorPick", texture_color_pick);
    r.insert("Ops.Gl.Textures.CopyTexture_v3", copy_texture_v3);
    r.insert("Ops.Gl.Textures.CopyTexture", copy_texture_v1);
    r.insert("Ops.Gl.Textures.SwitchTextures_v2", switch_textures_v2);
}
