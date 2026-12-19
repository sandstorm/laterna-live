//! StringEditor

use crate::engine::{Builder, Engine, Op, PortId};

struct StringEditor {
    v: PortId,
    out: PortId,
}

pub fn string_editor(b: &mut Builder) -> Box<dyn Op> {
    let v = b.in_string("value", "");
    b.in_string("Syntax", "text");
    let out = b.out_string("Result");
    Box::new(StringEditor { v, out })
}

impl Op for StringEditor {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.v {
            let v = e.get(self.v).clone();
            e.set(self.out, v);
        }
    }
}
