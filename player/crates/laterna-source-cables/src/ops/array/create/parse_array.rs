use crate::engine::{Builder, Op};
use super::string_to_array::StringToArray;

pub fn parse_array_v2(b: &mut Builder) -> Box<dyn Op> {
    let text = b.in_string("text", "1,2,3");
    let separator = b.in_string("separator", ",");
    let numbers = b.in_bool("Numbers", true);
    let parsed = b.out_trigger("Parsed");
    let arr = b.out_array("array");
    let len = b.out_number("length");
    let mut op = StringToArray { text, separator, numbers, trim: None, split_lines: None, arr, parsed, len };
    op.parse(b.e);
    Box::new(op)
}
