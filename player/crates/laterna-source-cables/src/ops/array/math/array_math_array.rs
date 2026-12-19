//! Ops.Array.ArrayMathArray (legacy)

use std::rc::Rc;
use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::js::{js_max_signed_zero, js_min_signed_zero};

struct ArrayMathArray {
    a: PortId,
    b: PortId,
    func: PortId,
    out: PortId,
    out_length: PortId,
    /// index into ["+", "-", "*", "/", "%", "min", "max"]; kept when the switch holds an unknown value
    mode: u8,
}

pub fn array_math_array(b: &mut Builder) -> Box<dyn Op> {
    let mut op = ArrayMathArray {
        a: b.in_array("array 0"),
        b: b.in_array("array 1"),
        func: b.in_string("Math function", "+"),
        out: b.out_array("Array result"),
        out_length: b.out_number("Array length"),
        mode: 0,
    };
    op.update(b.e);
    Box::new(op)
}

impl ArrayMathArray {
    fn update(&mut self, e: &mut Engine) {
        // JS empties its result array in place first (l.length = 0), also when nothing is set
        // below; that aliasing is not modelled (downstream ops keep the last array they got).
        let (a, b) = match (e.get(self.a), e.get(self.b)) {
            (Value::Arr(a), Value::Arr(b)) => (a.clone(), b.clone()),
            (Value::None, _) | (_, Value::None) => {
                e.set_num(self.out_length, 0.0);
                return;
            }
            _ => return, // string arrays (StrArray): not supported
        };
        if a.len() != b.len() {
            return; // ui error "Arrays do not have the same length !"
        }
        let f: fn(f64, f64) -> f64 = match self.mode {
            0 => |x, y| x + y,
            1 => |x, y| x - y,
            2 => |x, y| x * y,
            3 => |x, y| x / y,
            4 => |x, y| x % y,
            5 => js_min_signed_zero,
            _ => js_max_signed_zero,
        };
        let r: Vec<f64> = a.iter().zip(b.iter()).map(|(&x, &y)| f(x, y)).collect();
        let n = r.len() as f64;
        e.set(self.out, Value::None);
        e.set_num(self.out_length, n);
        e.set(self.out, Value::Arr(Rc::new(r)));
    }
}

impl Op for ArrayMathArray {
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
