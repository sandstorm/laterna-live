//! Ops.Gl.ImageCompose.*: generated images (checkerboard, stripes, grid, shapes, gradients, waveform, plasma).

mod checker_board;
mod circle_texture;
mod gradient;
mod grid_texture;
mod plasma;
mod rectangle_texture;
mod shapes2d;
mod spec_hooks;
mod stripes;
mod waveform;
mod waveform_gradient;

use crate::ops::Registry;
use crate::ops::gl::image_compose::effect::effect;
use checker_board::CHECKER_BOARD_V2;
use circle_texture::CIRCLE_TEXTURE_V4;
use gradient::GRADIENT_V2;
use grid_texture::GRID_TEXTURE_V2;
use plasma::PLASMA_V2;
use rectangle_texture::RECTANGLE_TEXTURE_V5;
use shapes2d::SHAPES2D_V2;
use stripes::STRIPES_V4;
use waveform::WAVEFORM_V3;
use waveform_gradient::WAVEFORM_GRADIENT_V4;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.ImageCompose.CheckerBoard_v2", |b| effect(b, &CHECKER_BOARD_V2));
    r.insert("Ops.Gl.ImageCompose.CircleTexture_v4", |b| effect(b, &CIRCLE_TEXTURE_V4));
    r.insert("Ops.Gl.ImageCompose.Gradient_v2", |b| effect(b, &GRADIENT_V2));
    r.insert("Ops.Gl.ImageCompose.GridTexture_v2", |b| effect(b, &GRID_TEXTURE_V2));
    r.insert("Ops.Gl.ImageCompose.Plasma_v2", |b| effect(b, &PLASMA_V2));
    r.insert("Ops.Gl.ImageCompose.RectangleTexture_v5", |b| effect(b, &RECTANGLE_TEXTURE_V5));
    r.insert("Ops.Gl.ImageCompose.Shapes2d_v2", |b| effect(b, &SHAPES2D_V2));
    r.insert("Ops.Gl.ImageCompose.Stripes_v4", |b| effect(b, &STRIPES_V4));
    r.insert("Ops.Gl.ImageCompose.Waveform_v3", |b| effect(b, &WAVEFORM_V3));
    r.insert("Ops.Gl.ImageCompose.WaveformGradient_v4", |b| effect(b, &WAVEFORM_GRADIENT_V4));
}
