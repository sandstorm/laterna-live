//! Uniform setters and define hooks shared by the specs in this folder.

use crate::cgl::{Shader, UniformValue};
use crate::ops::gl::image_compose::effect::Ctx;

pub(super) fn set_f(s: &mut Shader, name: &str, v: f64) {
    s.set_uniform(name, UniformValue::F1(v as f32));
}

/// patch.freeTimer.get(): seconds since the patch started, 0 before the first frame
pub(super) fn free_timer(c: &Ctx) -> f64 {
    c.e.free_timer()
}

/// the aspect uniform set from currentTextureEffect.aspectRatio before the pass
pub(super) fn aspect(c: &Ctx, s: &mut Shader) -> bool {
    set_f(s, "aspect", c.aspect as f64);
    true
}

/// toggles NAME_R/_G/_B for an Offset X/Y/Z switch port
pub(super) fn offset_defines(c: &Ctx, s: &mut Shader) {
    for (axis, port) in [("X", "Offset X"), ("Y", "Offset Y"), ("Z", "Offset Z")] {
        let v = c.str(port);
        for ch in ["R", "G", "B"] {
            s.toggle_define(&format!("OFFSET_{axis}_{ch}"), v == ch);
        }
    }
}

pub(super) fn offset_map_defines(c: &Ctx, s: &mut Shader) {
    s.toggle_define("HAS_TEX_OFFSETMAP", c.texture("Offset"));
    s.toggle_define("HAS_TEX_MASK", c.texture("Mask"));
    for axis in ["X", "Y", "Z"] {
        let v = c.str(&format!("Offset {axis}"));
        for ch in ["R", "G", "B"] {
            s.toggle_define(&format!("OFFSET_{axis}_{ch}"), v == ch);
        }
    }
}

/// inSwitch("Harmonics", ["1".."5"]): the uniform takes parseFloat of the selection
pub(super) fn harmonics(c: &Ctx) -> f32 {
    c.num("Harmonics") as f32
}
