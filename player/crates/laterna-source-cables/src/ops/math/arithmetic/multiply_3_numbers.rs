//! Ops.Math.Multiply3Numbers

use crate::engine::{Builder, Engine, Op, PortId};

struct Multiply3Numbers {
    rgb: [PortId; 3],
    mul: PortId,
    out: [PortId; 3],
}

pub fn multiply_3_numbers(b: &mut Builder) -> Box<dyn Op> {
    let rgb = [b.in_float("R", 0.0), b.in_float("G", 0.0), b.in_float("B", 0.0)];
    let mul = b.in_float("Multiply", 1.0);
    let out = [b.out_number("ResultR"), b.out_number("ResultG"), b.out_number("ResultB")];
    Box::new(Multiply3Numbers { rgb, mul, out })
}

impl Op for Multiply3Numbers {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let m = e.num(self.mul);
        for k in 0..3 {
            let v = e.num(self.rgb[k]) * m;
            e.set(self.out[k], crate::engine::Value::Num(v));
        }
    }
}
