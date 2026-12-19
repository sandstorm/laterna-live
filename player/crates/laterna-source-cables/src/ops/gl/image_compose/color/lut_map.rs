use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::gl::image_compose::effect::{Effect, P, Spec, U, new_effect, no_defines, no_pre};

static LUT_MAP: Spec = Spec {
    name: "Ops.Gl.ImageCompose.LUTMap",
    frag: shader!("ops/Ops.Gl.ImageCompose.LUTMap/att_lut.frag"),
    ports: &[P::Trigger("render"), P::OutTrigger("trigger"), P::Texture("LUT Image"), P::Float("Amount", 1.0)],
    uniforms: &[U::Tex("tex", 0), U::Tex("texLut", 1), U::F("amount", "Amount")],
    textures: &[(1, "LUT Image")],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};

/// LUTMap returns before drawing *and* before triggering on when no LUT texture is set.
struct LutMap {
    fx: Effect,
    lut: PortId,
}

impl Op for LutMap {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if e.texture(self.lut).is_none() {
            return;
        }
        self.fx.triggered(e, p);
    }
}

pub fn lut_map(b: &mut Builder) -> Box<dyn Op> {
    let fx = new_effect(b, &LUT_MAP);
    let lut = fx.port("LUT Image");
    Box::new(LutMap { fx, lut })
}
