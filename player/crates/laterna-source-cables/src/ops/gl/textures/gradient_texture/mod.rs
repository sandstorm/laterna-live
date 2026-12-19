//! Ops.Gl.GradientTexture: a gradient (JSON keys) rendered into a 1D or 2D texture plus an alpha mask.
//! The JS op fills Uint8Arrays (writes wrap modulo 256, out-of-range indices are dropped) and uploads
//! them with initFromData, which flips rows (UNPACK_FLIP_Y). It builds on the next frame
//! (addNextFrameOnceCallback), here in Op::before_frame.

mod blue_noise;
mod gradient_texture;
mod oklab;

use crate::ops::Registry;
use gradient_texture::gradient_texture;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.GradientTexture", gradient_texture);
}
