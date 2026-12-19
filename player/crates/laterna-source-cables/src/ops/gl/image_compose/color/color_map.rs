use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::gl::image_compose::effect::{Effect, P, Spec, U, new_effect, no_pre};

pub static COLOR_MAP_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.ColorMap_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.ColorMap_v2/att_colormap.frag"),
    ports: &[P::Trigger("render"), P::OutTrigger("trigger"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Texture("Gradient"), P::Str("Method", "Luminance"), P::Float("Min", 0.0), P::Float("Max", 1.0), P::Float("Position", 0.5)],
    uniforms: &[U::Tex("tex", 0), U::Tex("gradient", 1), U::F("pos", "Position"), U::F("vmin", "Min"), U::F("vmax", "Max"), U::F("amount", "Amount")],
    textures: &[(1, "Gradient")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        let m = c.str("Method");
        s.toggle_define("METH_LUMI", m == "Luminance");
        s.toggle_define("METH_CHANNELS", m == "Channels");
    },
    pre: no_pre,
};

/// ColorMap_v2 returns before triggering on when no gradient texture is set.
struct ColorMapV2(Effect);

pub fn color_map_v2(b: &mut Builder) -> Box<dyn Op> {
    Box::new(ColorMapV2(new_effect(b, &COLOR_MAP_V2)))
}

impl Op for ColorMapV2 {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if e.cgl.current_effect.is_none() || e.texture(self.0.ports["Gradient"]).is_none() {
            return;
        }
        self.0.triggered(e, p);
    }
}
