use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines, no_pre};

pub static BRIGHTNESS_CONTRAST: Spec = Spec {
    name: "brightnesscontrast",
    frag: shader!("ops/Ops.Gl.ImageCompose.BrightnessContrast/att_brightness_contrast.frag"),
    ports: &[P::Trigger("render"), P::Float("contrast", 0.5), P::Float("brightness", 0.5), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "contrast"), U::F("amountbright", "brightness")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};
