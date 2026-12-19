use crate::cgl::Stage;
use crate::engine::{Builder, Op};
use crate::shadermod::ModuleDef;
use super::simple_modifier::SimpleModifier;

/// Ops.Gl.ShaderEffects.TransformTextureCoordinates
pub fn transform_texture_coordinates(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let next = b.out_trigger("Trigger");
    let (tx, ty) = (b.in_float("Translate X", 0.0), b.in_float("Translate Y", 0.0));
    let (sx, sy) = (b.in_float("Repeat X", 1.0), b.in_float("Repeat Y", 1.0));
    let (fx, fy) = (b.in_bool("Flip X", false), b.in_bool("Flip Y", false));
    let rot = b.in_float("Rotation", 0.0);
    let mods = vec![ModuleDef {
        title: "Ops.Gl.ShaderEffects.TransformTextureCoordinates".into(), // op.name: names only, never pixels
        name: "MODULE_VERTEX_POSITION",
        priority: -2,
        src_body_vert: shader!("ops/Ops.Gl.ShaderEffects.TransformTextureCoordinates/att_trans.vert").into(),
        ..Default::default()
    }];
    let uniforms = vec![("MOD_trans", Stage::Vert, vec![tx, ty]), ("MOD_scale", Stage::Vert, vec![sx, sy]), ("MOD_rot", Stage::Vert, vec![rot])];
    Box::new(SimpleModifier::new(b.e, next, mods, uniforms, vec![("MOD_FLIPX", fx), ("MOD_FLIPY", fy)]))
}
