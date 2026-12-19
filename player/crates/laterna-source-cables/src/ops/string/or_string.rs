use crate::engine::{Builder, Dir, Engine, Kind, Op, PortId};
use crate::ops::multiport::{Multi, multi_op, truthy};
use crate::ops::vars::out_string;

/// Ops.String.OrString_v2: the first non-empty string
pub fn or_string_v2(b: &mut Builder) -> Box<dyn Op> {
    let m = Multi::new(b, "String ", Dir::In, Kind::String, 2);
    let out = b.out_string("Result");
    multi_op(m, vec![], vec![out], |o, e| {
        if let Some(p) = o.multi.ports().iter().find(|p| truthy(e.get(**p))) {
            let v = e.get(*p).clone();
            e.set(o.outs[0], v);
        }
    })
}

struct OrString {
    strs: Vec<PortId>,
    out: PortId,
}

pub fn or_string(b: &mut Builder) -> Box<dyn Op> {
    let strs = (1..=8).map(|i| b.in_string(&format!("String {}", i), "")).collect();
    Box::new(OrString { strs, out: out_string(b, "Result") })
}

impl Op for OrString {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        // str0 || str1 || ... || str7: the first truthy value, else the last one
        let last = *self.strs.last().unwrap();
        let p = self.strs.iter().copied().find(|&p| e.get(p).truthy()).unwrap_or(last);
        let v = e.get(p).clone();
        e.set(self.out, v);
    }
}
