use crate::engine::{Builder, Kind, Op};
use crate::ops::multiport::{multi_op, switch_op, switch_update};

/// Ops.Number.SwitchNumberMultiPort_v2
pub fn switch_number_multi_port_v2(b: &mut Builder) -> Box<dyn Op> {
    let (m, index, result, num) = switch_op(b, "Numbers", Kind::Value, "Number");
    multi_op(m, vec![index], vec![result, num], switch_update)
}
