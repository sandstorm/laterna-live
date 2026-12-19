//! Ops.Array.*: number arrays carried as `Value::Arr`. A JavaScript array hole (an index written past the end)
//! becomes NaN, which is what arithmetic on `undefined` gives.

pub(crate) mod access;
pub(crate) mod create;
pub(crate) mod edit;
pub(crate) mod math;
pub(crate) mod point_array;
pub(crate) mod random;
pub(crate) mod util;
pub(crate) mod vectors;

use crate::ops::Registry;

pub(crate) fn register(r: &mut Registry) {
    access::register(r);
    create::register(r);
    edit::register(r);
    math::register(r);
    point_array::register(r);
    random::register(r);
    vectors::register(r);
}
