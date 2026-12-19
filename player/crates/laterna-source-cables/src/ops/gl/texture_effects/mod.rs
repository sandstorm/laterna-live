//! Ops.Gl.TextureEffects.*: the old namespace of the ImageCompose ops. Most of these old versions are no
//! longer in the cables checkout: they were ported from the op code bundled in the corpus exports (the same code is
//! kept in conformance/legacy-ops for the reference runtime). Their shaders are in shaders/legacy/<op>/, copied
//! unchanged from the exports. Old names whose code equals a current op are registered next to that op.

mod circle_texture;
mod color;
mod draw_image;
mod draw_image_v3;
mod fast_blur;
mod fbm_noise;
mod image_compose;
mod kaleidoscope;
mod levels;
mod pixelate;
mod polar_coords;

use crate::ops::Registry;
use crate::ops::gl::image_compose::effect::effect;
use circle_texture::CIRCLE_TEXTURE_V2;
use color::COLOR_V1;
use draw_image::{draw_image_v1, draw_image_v2};
use draw_image_v3::draw_image_v3_texfx;
use fast_blur::fast_blur_v1;
use fbm_noise::FBM_NOISE_V1;
use image_compose::image_compose_v1;
use kaleidoscope::KALEIDOSCOPE_V1;
use levels::LEVELS_V1;
use pixelate::PIXELATE_V1;
use polar_coords::POLAR_COORDS;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.TextureEffects.CircleTexture_v2", |b| effect(b, &CIRCLE_TEXTURE_V2));
    r.insert("Ops.Gl.TextureEffects.Color", |b| effect(b, &COLOR_V1));
    r.insert("Ops.Gl.TextureEffects.DrawImage_v2", draw_image_v2);
    r.insert("Ops.Gl.TextureEffects.DrawImage_v3", draw_image_v3_texfx);
    r.insert("Ops.Gl.TextureEffects.DrawImage", draw_image_v1);
    r.insert("Ops.Gl.TextureEffects.FastBlur", fast_blur_v1);
    r.insert("Ops.Gl.TextureEffects.ImageCompose", image_compose_v1);
    r.insert("Ops.Gl.TextureEffects.Kaleidoscope", |b| effect(b, &KALEIDOSCOPE_V1));
    r.insert("Ops.Gl.TextureEffects.Levels", |b| effect(b, &LEVELS_V1));
    r.insert("Ops.Gl.TextureEffects.Noise.FBMNoise", |b| effect(b, &FBM_NOISE_V1));
    r.insert("Ops.Gl.TextureEffects.Pixelate", |b| effect(b, &PIXELATE_V1));
    r.insert("Ops.Gl.TextureEffects.PolarCoords", |b| effect(b, &POLAR_COORDS));
}
