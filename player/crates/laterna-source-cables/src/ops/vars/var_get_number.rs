use crate::engine::{Builder, Op};
use super::var_get::var_get;
use super::var_type::VarType;

pub fn var_get_number_v2(b: &mut Builder) -> Box<dyn Op> {
    var_get(b, VarType::Number)
}
