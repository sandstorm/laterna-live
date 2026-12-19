//! Ops.Gl.TextureEffects.DrawImage (v1)

use crate::cgl::{Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::gl::image_compose::effect::blend_defines;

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
