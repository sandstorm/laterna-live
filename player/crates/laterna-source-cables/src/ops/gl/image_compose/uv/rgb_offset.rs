use crate::ops::gl::image_compose::effect::{P, Spec, U, no_defines, no_pre};

pub static RGB_OFFSET_V2: Spec = Spec {
    name: "RGB offset",
    frag: shader!("ops/Ops.Gl.ImageCompose.RGBOffset_v2/att_offsetrgb.frag"),
    ports: &[
        P::Trigger("Render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0),
        P::Float("Red offset X", 0.05), P::Float("Red offset Y", 0.1), P::Float("Red amount", 1.0),
        P::Float("Green offset X", 0.0), P::Float("Green offset Y", 0.0), P::Float("Green amount", 1.0),
        P::Float("Blue offset X", 0.0), P::Float("Blue offset Y", 0.0), P::Float("Blue amount", 1.0), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("amount", "Amount"),
        U::F("offsetRedX", "Red offset X"), U::F("offsetRedY", "Red offset Y"), U::F("redAmount", "Red amount"),
        U::F("offsetGreenX", "Green offset X"), U::F("offsetGreenY", "Green offset Y"), U::F("greenAmount", "Green amount"),
        U::F("offsetBlueX", "Blue offset X"), U::F("offsetBlueY", "Blue offset Y"), U::F("blueAmount", "Blue amount"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: no_defines,
    pre: no_pre,
};
