//! Ops.Gl.ImageCompose.ImageCompose_* (the texture the effects draw into), DrawImage, Mix and texture differences.

use crate::cgl::{Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::Registry;
use crate::ops::gl::image_compose::effect::{DEFAULT_VERT, effect, Effect, new_effect_with_vert, no_defines, no_pre, P, Spec, U};
use crate::ops::gl::textures::texture::{filter_of, hdr_format, wrap_of};
use crate::texture::{Filter, PixelFormat, Texture, TextureEffect, Wrap};
use std::cell::RefCell;
use std::rc::Rc;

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

pub static DRAW_IMAGE_V3: Spec = Spec {
    name: "drawimage",
    frag: shader!("ops/Ops.Gl.ImageCompose.DrawImage_v3/att_drawimage.frag"),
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
    Box::new(DrawImageV3(new_effect_with_vert(b, &DRAW_IMAGE_V3, shader!("ops/Ops.Gl.ImageCompose.DrawImage_v3/att_drawimage.vert"))))
}

impl Op for DrawImageV3 {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        e.cgl.push_blend(false);
        self.0.triggered(e, p);
        e.cgl.pop_blend();
    }
}

// Ops.Gl.ImageCompose.ImageComposeSnapshot: copies the current image of the surrounding
// ImageCompose (CGL.CopyTexture "textureThief") and outputs it.

struct ImageComposeSnapshot {
    next: PortId,
    out_tex: PortId,
    shader: ShaderId,
    mesh: Option<crate::cgl::Mesh>,
    fb: Option<crate::ops::gl::framebuffer::Framebuffer2>,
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
            None => self.fb = Some(crate::ops::gl::framebuffer::Framebuffer2::new(&e.cgl.gl, w, h, src.format, 0, src.filter, src.wrap, true, true)),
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
        let src = format!("{defines}\n{}", shader!("ops/Ops.Gl.ImageCompose.MultiDrawImage/att_invert.frag")).replace("{{BLENDCODE}}", &code);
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

pub static MIX: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Mix",
    frag: shader!("ops/Ops.Gl.ImageCompose.Mix/att_mix.frag"),
    // the JS names its variables crosswise: "Texture 2" goes to tex1, "Texture 1" to tex2
    ports: &[P::Trigger("Render"), P::Texture("Texture 1"), P::Float("Fade", 0.0), P::Texture("Texture 2"), P::OutTrigger("trigger")],
    // JS creates "tex1" twice (units 0 then 1): the last one wins
    uniforms: &[U::Tex("tex1", 1), U::Tex("tex2", 2), U::F("fade", "Fade")],
    textures: &[(1, "Texture 2"), (2, "Texture 1")],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};

pub static TEXTURE_DIFFERENCE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.TextureDifference_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.TextureDifference_v2/att_tex_difference.frag"),
    ports: &[P::Trigger("render"), P::Texture("Texture 1"), P::Texture("Texture 2"), P::Float("Threshold", 0.0), P::OutTrigger("Next")],
    uniforms: &[U::Tex("tex", 0), U::Tex("tex1", 1), U::Tex("tex2", 2), U::F("threshold", "Threshold")],
    textures: &[(1, "Texture 1"), (2, "Texture 2")],
    blend: None,
    defines: no_defines,
    pre: |c, _| c.texture("Texture 1") && c.texture("Texture 2"),
};

pub static PIXEL_DIFFERENCE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.PixelDifference",
    frag: shader!("ops/Ops.Gl.ImageCompose.PixelDifference/att_slope.frag"),
    ports: &[P::Trigger("render"), P::Float("Strength", 4.0), P::Float("Step", 1.0), P::Str("Red", "Horizontal Difference Red"), P::Bool("Red Flip", false), P::Str("Green", "Vertical Difference Green"), P::Bool("Green Flip", false), P::Str("Blue", "Midpoint"), P::Bool("Blue Flip", false), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("strength", "Strength"), U::F("sstep", "Step"), U::Computed("pixel")],
    textures: &[],
    blend: None,
    defines: |c, s| {
        for (ch, port) in [("R", "Red"), ("G", "Green"), ("B", "Blue")] {
            let m = c.str(port);
            s.toggle_define(&format!("DIR_{ch}_HORIZONTAL"), m.contains("Horizontal"));
            for (def, word) in [("DIFF", "Difference"), ("AVG", "Average"), ("R", "Red"), ("G", "Green"), ("B", "Blue"), ("LUMI", "Luminance"), ("MID", "Midpoint"), ("ZERO", "Zero"), ("ONE", "One")] {
                s.toggle_define(&format!("METH_{ch}_{def}"), m.contains(word));
            }
        }
        s.toggle_define("FLIP_R", c.bool("Red Flip"));
        s.toggle_define("FLIP_G", c.bool("Green Flip"));
        s.toggle_define("FLIP_B", c.bool("Blue Flip"));
    },
    pre: |c, s| {
        s.set_uniform("pixel", UniformValue::F2([1.0 / c.src.width as f32, 1.0 / c.src.height as f32]));
        true
    },
};

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.ImageCompose.DrawImage_v3", draw_image_v3);
    r.insert("Ops.Gl.ImageCompose.ImageCompose_v2", image_compose_v2);
    r.insert("Ops.Gl.ImageCompose.ImageCompose_v3", image_compose_v3);
    r.insert("Ops.Gl.ImageCompose.ImageCompose_v4", image_compose_v4);
    r.insert("Ops.Gl.ImageCompose.ImageComposeSnapshot", image_compose_snapshot);
    r.insert("Ops.Gl.ImageCompose.Mix", |b| effect(b, &MIX));
    r.insert("Ops.Gl.ImageCompose.MultiDrawImage", multi_draw_image);
    r.insert("Ops.Gl.ImageCompose.PixelDifference", |b| effect(b, &PIXEL_DIFFERENCE));
    r.insert("Ops.Gl.ImageCompose.TextureDifference_v2", |b| effect(b, &TEXTURE_DIFFERENCE_V2));
    r.insert("Ops.Gl.TextureEffects.ImageCompose_v2", image_compose_v2);
    r.insert("Ops.Gl.TextureEffects.ImageCompose_v3", image_compose_v3);
}
