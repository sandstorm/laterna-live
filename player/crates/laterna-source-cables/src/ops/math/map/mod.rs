//! Ops.Math.*: mapping, clamping, interpolation and easing.

mod clamp;
mod ease;
mod index_fraction;
mod interpolate;
mod map_range;
mod schlick_bias;

use crate::ops::Registry;
use clamp::clamp;
use ease::ease;
use index_fraction::index_fraction;
use interpolate::interpolate;
use map_range::map_range;
use schlick_bias::schlick_bias;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Math.Clamp", clamp);
    r.insert("Ops.Math.Ease", ease);
    r.insert("Ops.Math.IndexFraction", index_fraction);
    r.insert("Ops.Math.Interpolate", interpolate);
    r.insert("Ops.Math.MapRange", map_range);
    r.insert("Ops.Math.SchlickBias", schlick_bias);
}
