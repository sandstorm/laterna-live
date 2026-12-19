use crate::engine::{Builder, Kind, Op};
use crate::ops::multiport::{multi_op, switch_op, switch_update};

/// Ops.Array.SwitchArrayMultiPort_v2
pub fn switch_array_multi_port_v2(b: &mut Builder) -> Box<dyn Op> {
    let (m, index, result, num) = switch_op(b, "Arrays", Kind::Array, "Number");
    multi_op(m, vec![index], vec![result, num], switch_update)
}
