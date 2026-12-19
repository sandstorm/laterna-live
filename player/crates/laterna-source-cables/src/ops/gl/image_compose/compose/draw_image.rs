use crate::cgl::UniformValue;
use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::gl::image_compose::effect::{Effect, P, Spec, U, new_effect_with_vert};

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
