//! Ops.Math.*: ops that keep state between changes (accumulators, deltas, min/max since reset, averages).

mod accumulator;
mod add_up;
mod average;
mod delta;
mod delta_sum;
mod incrementor;
mod is_number_rising;
mod simple_moving_average;
mod since_reset;

use crate::ops::Registry;
use accumulator::accumulator;
use add_up::add_up;
use average::average_v2;
use delta::delta;
use delta_sum::delta_sum;
use incrementor::incrementor;
use is_number_rising::is_number_rising;
use simple_moving_average::simple_moving_average;
use since_reset::{max_since_reset_v2, min_since_reset_v2};

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Math.Accumulator", accumulator);
    r.insert("Ops.Math.AddUp", add_up);
    r.insert("Ops.Math.Average_v2", average_v2);
    r.insert("Ops.Math.Delta", delta);
    r.insert("Ops.Math.DeltaSum", delta_sum);
    r.insert("Ops.Math.Incrementor", incrementor);
    r.insert("Ops.Math.IsNumberRising", is_number_rising);
    r.insert("Ops.Math.MaxSinceReset_v2", max_since_reset_v2);
    r.insert("Ops.Math.MinSinceReset_v2", min_since_reset_v2);
    r.insert("Ops.Math.SimpleMovingAverage", simple_moving_average);
}
