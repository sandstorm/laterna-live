use crate::cgl::Stage;
use crate::engine::{Builder, Op, PortId};
use crate::shadermod::ModuleDef;
use super::simple_modifier::SimpleModifier;

/// Ops.Gl.ShaderEffects.FresnelGlow: adds a fresnel rim colour (R, G, B default to Math.random())
pub fn fresnel_glow(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Trigger In");
    let active = b.in_bool("Active", true);
    let rgb: Vec<PortId> = ["R", "G", "B"]
        .into_iter()
        .map(|n| {
            let p = b.in_float(n, 0.0);
            let v = b.random();
            b.e.set_num(p, v);
            p
        })
        .collect();
    let intensity = b.in_float("Fresnel Intensity", 1.0);
    let exponent = b.in_float("Fresnel Exponent", 2.5);
    let next = b.out_trigger("Trigger Out");
    let mods = vec![
        ModuleDef {
            title: "fresnelGlow".into(),
            name: "MODULE_VERTEX_POSITION",
            priority: 2,
            src_head_vert: shader!("ops/Ops.Gl.ShaderEffects.FresnelGlow/att_fresnel_head.vert").into(),
            src_body_vert: shader!("ops/Ops.Gl.ShaderEffects.FresnelGlow/att_fresnel_body.vert").into(),
            ..Default::default()
        },
        ModuleDef {
            title: "fresnelGlow".into(),
            name: "MODULE_COLOR",
            src_head_frag: shader!("ops/Ops.Gl.ShaderEffects.FresnelGlow/att_fresnel_head.frag").into(),
            src_body_frag: shader!("ops/Ops.Gl.ShaderEffects.FresnelGlow/att_fresnel_body.frag").into(),
            ..Default::default()
        },
    ];
    let uniforms = vec![("MOD_inFresnel", Stage::Both, vec![rgb[0], rgb[1], rgb[2], intensity]), ("MOD_inFresnelExponent", Stage::Both, vec![exponent])];
    Box::new(SimpleModifier::new(b.e, next, mods, uniforms, vec![("ENABLE_FRESNEL_MOD", active)]))
}
