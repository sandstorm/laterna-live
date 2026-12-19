//! NumberToString_v2

use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::js::js_number_to_string;
use super::js_string::{js_string, set_str};

struct NumberToStringV2 {
    val: PortId,
    dec: PortId,
    out: PortId,
}

pub fn number_to_string_v2(b: &mut Builder) -> Box<dyn Op> {
    let val = b.in_float("Number", 0.0);
    let dec = b.in_float("Decimal Places", 4.0);
    let out = b.out_string("Result");
    let op = NumberToStringV2 { val, dec, out };
    op.update(b.e); // updateDecm(); update();
    Box::new(op)
}

impl NumberToStringV2 {
    fn update(&self, e: &mut Engine) {
        let dp = e.num(self.dec);
        let do_dec = dp < 100.0;
        let v = e.num(self.val);
        let s = if do_dec {
            let decm = 10f64.powf(dp);
            js_number_to_string((v * decm + 0.5).floor() / decm) // Math.round
        } else if e.get(self.val).truthy() {
            js_string(e.get(self.val))
        } else {
            "0".into()
        };
        set_str(e, self.out, s);
    }
}

impl Op for NumberToStringV2 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        self.update(e);
    }
}
