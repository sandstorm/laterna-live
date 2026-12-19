//! Ops.String.String_v3

use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::vars::out_string;

struct StringV3 {
    v: PortId,
    result: PortId,
}

pub fn string_v3(b: &mut Builder) -> Box<dyn Op> {
    Box::new(StringV3 { v: b.in_string("value", ""), result: b.out_string("String") })
}

impl Op for StringV3 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = e.get(self.v).clone();
        e.set(self.result, v);
    }
}

// Ops.String.String_v2 / OrString
struct StringV2 {
    v: PortId,
    out: PortId,
}

pub fn string_v2(b: &mut Builder) -> Box<dyn Op> {
    Box::new(StringV2 { v: b.in_string("value", ""), out: out_string(b, "String") })
}

impl Op for StringV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.v {
            let v = e.get(self.v).clone();
            e.set(self.out, v);
        }
    }
}
