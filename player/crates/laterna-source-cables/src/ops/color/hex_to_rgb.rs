//! Ops.Color.HexToRGB_v2

use std::rc::Rc;
use crate::engine::{Builder, Engine, Op, PortId, Value};
use super::hex_digits::{parse_hex, substring};

struct HexToRgbV2 {
    hex: PortId,
    bytes: PortId,
    r: PortId,
    g: PortId,
    b: PortId,
    arr: PortId,
}

pub fn hex_to_rgb_v2(b: &mut Builder) -> Box<dyn Op> {
    Box::new(HexToRgbV2 {
        hex: b.in_string("Hex", "#ff0000"),
        bytes: b.in_bool("Bytes", false),
        r: b.out_number("R"),
        g: b.out_number("G"),
        b: b.out_number("B"),
        arr: b.out_array("RGB Array"),
    })
}

impl Op for HexToRgbV2 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let s = e.get(self.hex).as_str();
        // cutHex: "#rrggbb" -> "rrggbb", anything else unchanged
        let h = if s.starts_with('#') { substring(&s, 1, 7) } else { s.as_str() };
        // parseInt(..., 16) || 0
        let part = |a, b| { let v = parse_hex(substring(h, a, b)); if v.is_nan() { 0.0 } else { v } };
        let (mut r, mut g, mut bl) = (part(0, 2), part(2, 4), part(4, 6));
        if !e.bool(self.bytes) {
            r /= 255.0;
            g /= 255.0;
            bl /= 255.0;
        }
        e.set_num(self.r, r);
        e.set_num(self.b, bl);
        e.set_num(self.g, g);
        e.set(self.arr, Value::Arr(Rc::new(vec![r, g, bl])));
    }
}
