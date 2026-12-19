use std::rc::Rc;
use crate::engine::{Builder, Op, Value};
use crate::ops::array::util::StrArray;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.String.Split_v2 (legacy): an array of strings
pub fn split_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[S("Input String", "1,2,3"), S("Separator", ","), B("Split Lines", false), OA("Result")], true, |c, ev| {
        if !matches!(ev, Ev::Init | Ev::Change(0..=2)) {
            return;
        }
        let s = c.s(0);
        if s.is_empty() {
            return;
        }
        let sep = if c.b(2) { "\n".to_string() } else { c.s(1).to_string() };
        // "abc".split("") splits into UTF-16 units; chars are close enough here
        let parts: Vec<String> = if sep.is_empty() { s.chars().map(|ch| ch.to_string()).collect() } else { s.split(sep.as_str()).map(String::from).collect() };
        c.setv(3, Value::Obj(Rc::new(StrArray(parts))));
    })
}
