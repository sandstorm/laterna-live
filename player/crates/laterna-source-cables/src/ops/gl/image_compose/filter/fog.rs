use crate::cgl::UniformValue;
use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::gl::image_compose::effect::{Effect, P, Spec, U, new_effect_with_vert, no_defines};

pub static FOG_V4: Spec = Spec {
    name: "Fog",
    frag: shader!("ops/Ops.Gl.ImageCompose.Fog_v4/att_fog.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("blendMode"), P::Float("Amount", 1.0), P::Texture("Depth Texture"), P::Texture("Gradient Texture"),
        P::Texture("Background Texture"), P::Float("Fog Start", 1.0), P::Float("Fog End", 8.0), P::Float("Fog Density", 1.0),
        P::Bool("Ignore Infinity", false), P::Float("nearplane", 0.1), P::Float("farplane", 20.0),
        P::Float("Fog R", 0.6), P::Float("Fog G", 0.6), P::Float("Fog B", 0.6), P::Float("Fog A", 1.0), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::F("inAmount", "Amount"), U::Tex("tex", 0), U::Tex("texDepth", 1), U::Tex("texGradient", 2), U::Tex("texBg", 3),
        U::F("farPlane", "farplane"), U::F("nearPlane", "nearplane"), U::Computed("aspectRatio"), U::Computed("inFogColor"),
        U::F("inFogDensity", "Fog Density"), U::F("inFogStart", "Fog Start"), U::F("inFogEnd", "Fog End"),
    ],
    textures: &[(1, "Depth Texture"), (2, "Gradient Texture"), (3, "Background Texture")],
    blend: Some(("blendMode", "Amount", false)),
    defines: no_defines,
    pre: |c, s| {
        if !c.texture("Depth Texture") {
            return false;
        }
        s.set_uniform("aspectRatio", UniformValue::F1((c.src.height as f64 / c.src.width as f64) as f32));
        s.set_uniform("inFogColor", UniformValue::F4(["Fog R", "Fog G", "Fog B", "Fog A"].map(|p| c.num(p) as f32)));
        true
    },
};

/// Fog_v4 only updates its defines (background / gradient texture, Ignore Infinity) on a render
/// after one of its two colour textures changed (the flag is never reset).
struct FogV4 {
    fx: Effect,
    textures_changed: bool,
}

pub fn fog_v4(b: &mut Builder) -> Box<dyn Op> {
    let fx = new_effect_with_vert(b, &FOG_V4, shader!("ops/Ops.Gl.ImageCompose.Fog_v4/att_fog.vert"));
    Box::new(FogV4 { fx, textures_changed: false })
}

impl Op for FogV4 {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if p == self.fx.ports["Gradient Texture"] || p == self.fx.ports["Background Texture"] {
            self.textures_changed = true;
        }
    }

    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if e.cgl.current_effect.is_none() {
            return;
        }
        if self.textures_changed {
            let bg = e.texture(self.fx.ports["Background Texture"]).is_some();
            let inf = e.bool(self.fx.ports["Ignore Infinity"]);
            let grad = e.texture(self.fx.ports["Gradient Texture"]).is_some();
            let s = &mut e.cgl.shaders[self.fx.shader];
            s.toggle_define("HAS_BG_TEX", bg);
            s.toggle_define("IGNORE_INF", inf);
            s.toggle_define("HAS_GRADIENT_TEX", grad);
        }
        self.fx.triggered(e, p);
    }
}
