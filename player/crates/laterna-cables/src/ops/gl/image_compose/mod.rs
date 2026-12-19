//! Ops.Gl.ImageCompose.*: image composition. Most effect ops share one shape (cgl_textureeffect.js): a
//! full-screen pass with the op's fragment shader, uniforms fed from ports, optional blend modes. They are
//! described as data (`effect::Spec`) and run by `effect::Effect`; each spec lists ports in the same order as
//! the JavaScript op, which keeps Math.random() defaults in step.

pub(crate) mod color;
pub(crate) mod compose;
pub(crate) mod effect;
pub(crate) mod filter;
pub(crate) mod generate;
pub(crate) mod key;
pub(crate) mod math;
pub(crate) mod noise;
pub(crate) mod uv;

use crate::ops::Registry;

pub(crate) fn register(r: &mut Registry) {
    color::register(r);
    compose::register(r);
    filter::register(r);
    generate::register(r);
    key::register(r);
    math::register(r);
    noise::register(r);
    uv::register(r);
}
