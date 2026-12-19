use crate::cgl::UniformValue;
use crate::ops::gl::image_compose::effect::{P, Spec, U};

pub static PSEUDO_LENS_FLARES: Spec = Spec {
    name: "Ops.Gl.ImageCompose.PseudoLensFlares",
    frag: shader!("ops/Ops.Gl.ImageCompose.PseudoLensFlares/att_lensflares.frag"),
    ports: &[
        P::Trigger("render"), P::Float("Ghosts", 1.0), P::Float("Num Ghosts", 3.0), P::Float("Dispersal", 0.5), P::Float("Halo", 1.0),
        P::Float("Halo Width", 0.5), P::Texture("Color Lookup"), P::OutTrigger("trigger"),
    ],
    uniforms: &[U::Tex("tex", 0), U::Tex("texLookup", 1), U::F("haloWidth", "Halo Width"), U::Computed("numGhosts"), U::F("dispersal", "Dispersal"), U::F("amountGhosts", "Ghosts"), U::F("amountHalo", "Halo")],
    textures: &[(1, "Color Lookup")],
    blend: None,
    defines: |c, s| s.toggle_define("TEX_LOOPUP", c.texture("Color Lookup")),
    pre: |c, s| {
        s.set_uniform("numGhosts", UniformValue::I1(c.num("Num Ghosts") as i32));
        true
    },
};
