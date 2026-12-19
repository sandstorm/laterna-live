//! Ops.Gl.ImageCompose.ImageCompose_* (the texture the effects draw into), DrawImage, Mix and texture differences.

mod draw_image;
mod image_compose;
mod image_compose_snapshot;
mod image_compose_v2;
mod mix;
mod multi_draw_image;
mod pixel_difference;
mod texture_difference;

pub(crate) use draw_image::draw_image_v3;

use crate::ops::Registry;
use crate::ops::gl::image_compose::effect::effect;
use image_compose::{image_compose_v3, image_compose_v4};
use image_compose_snapshot::image_compose_snapshot;
use image_compose_v2::image_compose_v2;
use mix::MIX;
use multi_draw_image::multi_draw_image;
use pixel_difference::PIXEL_DIFFERENCE;
use texture_difference::TEXTURE_DIFFERENCE_V2;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.ImageCompose.DrawImage_v3", draw_image_v3);
    r.insert("Ops.Gl.ImageCompose.ImageCompose_v2", image_compose_v2);
    r.insert("Ops.Gl.ImageCompose.ImageCompose_v3", image_compose_v3);
    r.insert("Ops.Gl.ImageCompose.ImageCompose_v4", image_compose_v4);
    r.insert("Ops.Gl.ImageCompose.ImageComposeSnapshot", image_compose_snapshot);
    r.insert("Ops.Gl.ImageCompose.Mix", |b| effect(b, &MIX));
    r.insert("Ops.Gl.ImageCompose.MultiDrawImage", multi_draw_image);
    r.insert("Ops.Gl.ImageCompose.PixelDifference", |b| effect(b, &PIXEL_DIFFERENCE));
    r.insert("Ops.Gl.ImageCompose.TextureDifference_v2", |b| effect(b, &TEXTURE_DIFFERENCE_V2));
    r.insert("Ops.Gl.TextureEffects.ImageCompose_v2", image_compose_v2);
    r.insert("Ops.Gl.TextureEffects.ImageCompose_v3", image_compose_v3);
}
