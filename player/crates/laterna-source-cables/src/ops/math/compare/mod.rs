//! Ops.Math.Compare.*: comparisons with 0/1 results.

mod between;
mod between_equals;
mod compare_numbers;
mod equals;
mod greater_or_equals;
mod greater_than;
mod if_between_then;
mod is_even;
mod less_than;

use crate::ops::Registry;
use between::between;
use between_equals::between_equals;
use compare_numbers::compare_numbers;
use equals::equals;
use greater_or_equals::greater_or_equals;
use greater_than::greater_than;
use if_between_then::if_between_then;
use is_even::is_even;
use less_than::less_than;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Math.Compare.Between", between);
    r.insert("Ops.Math.Compare.BetweenEquals", between_equals);
    r.insert("Ops.Math.Compare.CompareNumbers", compare_numbers);
    r.insert("Ops.Math.Compare.Equals", equals);
    r.insert("Ops.Math.Compare.GreaterOrEquals", greater_or_equals);
    r.insert("Ops.Math.Compare.GreaterThan", greater_than);
    r.insert("Ops.Math.Compare.IfBetweenThen", if_between_then);
    r.insert("Ops.Math.Compare.IsEven", is_even);
    r.insert("Ops.Math.Compare.LessThan", less_than);
}
