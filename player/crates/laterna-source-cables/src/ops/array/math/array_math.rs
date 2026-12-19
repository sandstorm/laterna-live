//! Ops.Array.ArrayMath (legacy)

use std::rc::Rc;
use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::js::{js_max_signed_zero, js_min_signed_zero};

struct ArrayMath {
    arr: PortId,
    num: PortId,
    func: PortId,
    out: PortId,
    out_length: PortId,
    /// index into ["+", "-", "*", "/", "%", "min", "max"]; kept when the switch holds an unknown value
    mode: u8,
}

pub fn array_math(b: &mut Builder) -> Box<dyn Op> {
    let mut op = ArrayMath {
        arr: b.in_array("array 0"),
        num: b.in_float("Number for math", 0.0),
        func: b.in_string("Math function", "+"),
        out: b.out_array("Array result"),
        out_length: b.out_number("Array length"),
        mode: 0,
    };
    op.update(b.e);
    Box::new(op)
}

impl ArrayMath {
    fn update(&mut self, e: &mut Engine) {
        let a = match e.get(self.arr) {
            Value::Arr(a) => a.clone(),
            Value::None => {
                e.set_num(self.out_length, 0.0);
                e.set(self.out, Value::None);
                return;
            }
            _ => return, // string arrays (StrArray): not supported
        };
        let n = e.num(self.num);
        let f: fn(f64, f64) -> f64 = match self.mode {
            0 => |x, y| x + y,
            1 => |x, y| x - y,
            2 => |x, y| x * y,
            3 => |x, y| x / y,
            4 => |x, y| x % y,
            5 => js_min_signed_zero,
            _ => js_max_signed_zero,
        };
        let r: Vec<f64> = a.iter().map(|&x| f(x, n)).collect();
        let len = r.len() as f64;
        e.set(self.out, Value::Arr(Rc::new(r)));
        e.set_num(self.out_length, len);
    }
}

impl Op for ArrayMath {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.func {
            let f = e.get(self.func).as_str();
            if let Some(i) = ["+", "-", "*", "/", "%", "min", "max"].iter().position(|m| *m == f) {
                self.mode = i as u8;
            }
        }
        self.update(e);
    }
}
