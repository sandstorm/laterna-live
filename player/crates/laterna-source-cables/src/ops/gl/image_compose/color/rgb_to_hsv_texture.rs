use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static RGB_TO_HSV_TEXTURE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.RgbToHsvTexture",
    frag: shader!("ops/Ops.Gl.ImageCompose.RgbToHsvTexture/att_tonormal.frag"),
    ports: &[P::Trigger("render"), P::Str("Output RGB", "HSB"), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0)],
    textures: &[],
    blend: None,
    defines: |c, s| {
        let m = c.str("Output RGB");
        s.toggle_define("OUT_HSB", m == "HSB");
        s.toggle_define("OUT_H", m == "Hue");
        s.toggle_define("OUT_S", m == "Sat");
        s.toggle_define("OUT_B", m == "Bright");
        s.toggle_define("OUT_SB", m == "Sat*Bright");
    },
    pre: no_pre,
};
