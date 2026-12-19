use crate::engine::{Builder, Kind, Op};
use crate::ops::multiport::{multi_op, switch_op, switch_update};

/// Ops.String.SwitchStringMultiPort_v2
pub fn switch_string_multi_port_v2(b: &mut Builder) -> Box<dyn Op> {
    let (m, index, result, num) = switch_op(b, "Strings", Kind::String, "String");
    multi_op(m, vec![index], vec![result, num], switch_update)
}
