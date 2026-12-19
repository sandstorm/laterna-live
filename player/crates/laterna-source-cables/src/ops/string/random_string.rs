use crate::engine::{Builder, MAX_TEXT, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.String.RandomString_v2 (Math.random)
pub fn random_string_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[S("chars", "cables"), F("Length", 10.0), T("Generate"), OS("Result")], true, |c, ev| {
        if matches!(ev, Ev::Init | Ev::Trigger(2)) {
            // Array.from(str): code points
            let chars: Vec<char> = c.s(0).chars().collect();
            let mut s = String::new();
            if !chars.is_empty() {
                let num = (chars.len() - 1) as f64;
                let len = c.limit("RandomString", c.n(1).abs(), MAX_TEXT);
                let mut i = 0.0;
                while i < len {
                    let k = (c.e.random.next() * num).round() as usize;
                    s.push(chars[k]);
                    i += 1.0;
                }
            }
            c.setv(3, Value::Str(s.into()));
        }
    })
}
