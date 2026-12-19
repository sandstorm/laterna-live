//! Ops.Math.*: numbers.

pub(crate) mod arithmetic;
pub(crate) mod compare;
pub(crate) mod expression;
pub(crate) mod geometry;
pub(crate) mod map;
pub(crate) mod over_time;
pub(crate) mod random;

use crate::ops::Registry;

pub(crate) fn register(r: &mut Registry) {
    arithmetic::register(r);
    compare::register(r);
    expression::register(r);
    geometry::register(r);
    map::register(r);
    over_time::register(r);
    random::register(r);
}
