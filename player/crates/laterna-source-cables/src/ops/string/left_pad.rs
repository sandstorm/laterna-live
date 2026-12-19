use crate::engine::{Builder, MAX_TEXT, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.String.LeftPad_v2
pub fn left_pad_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[S("Value", "1"), S("Char", "0"), F("Num", 4.0), OS("String")], true, |c, ev| {
        if !matches!(ev, Ev::Init | Ev::Change(0..=2)) {
            return;
        }
        let s = c.s(0);
        let ch = c.s(1);
        let n = c.limit("LeftPad", c.n(2), MAX_TEXT / ch.len().max(1) as f64);
        let mut pad = String::new();
        let mut i = 0.0;
        while i < n {
            pad.push_str(&ch);
            i += 1.0;
        }
        // pad.substring(0, pad.length - str.length) + str (UTF-16 lengths; a negative end is 0)
        let pad16: Vec<u16> = pad.encode_utf16().collect();
        let end = (pad16.len() as i64 - s.encode_utf16().count() as i64).clamp(0, pad16.len() as i64) as usize;
        let out = String::from_utf16_lossy(&pad16[..end]) + &s;
        c.setv(3, Value::Str(out.into()));
    })
}
