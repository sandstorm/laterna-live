//! Ops.Gl.* / Ops.Graphics.*: GL state around the children (clear, depth test, blending, colour mask, culling, layers).

mod blend_mode;
mod clear_color;
mod clear_depth;
mod color_mask;
mod depth_test;
mod face_culling;
mod gl_blend_func;
mod layer_sequence;

use crate::ops::Registry;
use blend_mode::blend_mode;
use clear_color::clear_color;
use clear_depth::clear_depth;
use color_mask::color_mask;
use depth_test::depth_test;
use face_culling::face_culling_v2;
use gl_blend_func::gl_blend_func;
use layer_sequence::layer_sequence;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.BlendMode", blend_mode);
    r.insert("Ops.Gl.ClearColor", clear_color);
    r.insert("Ops.Gl.ClearDepth", clear_depth);
    r.insert("Ops.Gl.ColorMask", color_mask);
    r.insert("Ops.Gl.DepthTest", depth_test);
    r.insert("Ops.Gl.FaceCulling_v2", face_culling_v2);
    r.insert("Ops.Gl.GlBlendFunc", gl_blend_func);
    r.insert("Ops.Gl.LayerSequence", layer_sequence);
    r.insert("Ops.Graphics.DepthTest", depth_test);
}
