//! Ops.Gl.ImageCompose.Math.*: per-pixel arithmetic on textures.

mod color_map_range;
mod math_round;
mod normalize;
mod rgb_math;
mod rgb_transform;
mod rgbe_to_float32;
mod tex_math_compare;

use crate::ops::Registry;
use crate::ops::gl::image_compose::effect::effect;
use color_map_range::COLOR_MAP_RANGE;
use math_round::MATH_ROUND;
use normalize::NORMALIZE;
use rgb_math::RGB_MATH;
use rgb_transform::RGB_TRANSFORM_V2;
use rgbe_to_float32::RGBE_TO_FLOAT32;
use tex_math_compare::TEX_MATH_COMPARE;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.ImageCompose.Math.ColorMapRange", |b| effect(b, &COLOR_MAP_RANGE));
    r.insert("Ops.Gl.ImageCompose.Math.Normalize", |b| effect(b, &NORMALIZE));
    r.insert("Ops.Gl.ImageCompose.Math.RgbeToFloat32Texture", |b| effect(b, &RGBE_TO_FLOAT32));
    r.insert("Ops.Gl.ImageCompose.Math.RgbMath", |b| effect(b, &RGB_MATH));
    r.insert("Ops.Gl.ImageCompose.Math.RgbTransform_v2", |b| effect(b, &RGB_TRANSFORM_V2));
    r.insert("Ops.Gl.ImageCompose.Math.Round", |b| effect(b, &MATH_ROUND));
    r.insert("Ops.Gl.ImageCompose.Math.TexMathCompare", |b| effect(b, &TEX_MATH_COMPARE));
}
