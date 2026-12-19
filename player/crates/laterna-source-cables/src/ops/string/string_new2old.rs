//! StringNew2Old (legacy)

use crate::engine::{Builder, Engine, Op, PortId, Value};

struct StringNew2Old {
    s: PortId,
    out: PortId,
}

pub fn string_new2old(b: &mut Builder) -> Box<dyn Op> {
    let s = b.in_string("String", "");
    let out = b.out_number("Result"); // outValue
    Box::new(StringNew2Old { s, out })
}

impl Op for StringNew2Old {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = e.get(self.s).clone();
        if !matches!(v, Value::Num(n) if n == 0.0) {
            e.set(self.out, v);
        }
    }
}
