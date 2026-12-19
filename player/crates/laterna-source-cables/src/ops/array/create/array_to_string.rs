//! Ops.Array.ArrayToString_v3

use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::array::util::StrArray;
use crate::ops::js::js_number_to_string;

struct ArrayToStringV3 {
    arr: PortId,
    separator: PortId,
    prefix: PortId,
    new_line: PortId,
    out: PortId,
}

pub fn array_to_string_v3(b: &mut Builder) -> Box<dyn Op> {
    Box::new(ArrayToStringV3 {
        arr: b.in_array("Array"),
        separator: b.in_string("Seperator", ","),
        prefix: b.in_string("Prefix", ""),
        new_line: b.in_bool("New Line", false),
        out: b.out_string("Result"),
    })
}

impl Op for ArrayToStringV3 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let prefix = e.get(self.prefix).as_str();
        let mut sep = e.get(self.separator).as_str();
        if e.bool(self.new_line) {
            sep.push('\n');
        }
        sep += &prefix;
        // Array.prototype.join; undefined/null elements (NaN here) would print "" in JavaScript
        let items: Option<Vec<String>> = match e.get(self.arr) {
            Value::Arr(a) => Some(a.iter().map(|&x| js_number_to_string(x)).collect()),
            Value::Obj(o) => o.downcast_ref::<StrArray>().map(|s| s.0.clone()),
            _ => None,
        };
        let result = items.map_or(String::new(), |items| prefix + &items.join(&sep));
        e.set(self.out, Value::Str(result.into()));
    }
}
