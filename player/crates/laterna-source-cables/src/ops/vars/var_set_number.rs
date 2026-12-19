use crate::engine::{Builder, Op};
use super::var_set::var_set;
use super::var_type::VarType;

pub fn var_set_number_v2(b: &mut Builder) -> Box<dyn Op> {
    var_set(b, VarType::Number)
}
