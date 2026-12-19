//! Ops.Json.ParseObject_v2 (needed as a source for the object ops)

use std::rc::Rc;
use serde_json::Value as Json;
use crate::engine::{Builder, Engine, Op, PortId, Value};

struct ParseObject {
    s: PortId,
    out: PortId,
    valid: PortId,
}

pub fn parse_object_v2(b: &mut Builder) -> Box<dyn Op> {
    let s = b.in_string("JSON String", "{}");
    let out = b.out_object("Result");
    let valid = b.out_number("Valid");
    let op = ParseObject { s, out, valid };
    op.parse(b.e);
    Box::new(op)
}

impl ParseObject {
    fn parse(&self, e: &mut Engine) {
        let s = e.get(self.s).clone();
        if !s.truthy() {
            e.set(self.out, Value::None);
            e.set(self.valid, Value::Num(0.0));
            return;
        }
        match serde_json::from_str::<Json>(&s.as_str()) {
            Ok(j) => {
                let v = if j.is_null() { Value::None } else { Value::Obj(Rc::new(j)) };
                e.set(self.out, v);
                e.set(self.valid, Value::Num(1.0));
            }
            Err(_) => e.set(self.valid, Value::Num(0.0)),
        }
    }
}

impl Op for ParseObject {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.s {
            self.parse(e);
        }
    }
}
