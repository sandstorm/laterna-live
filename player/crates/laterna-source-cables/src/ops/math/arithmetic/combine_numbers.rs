//! number1 and number2 combined (`CombineNumbers`): Ops.Math.Sum / Multiply.

use crate::engine::{Builder, Engine, Op, PortId};

pub(crate) struct CombineNumbers {
    pub(crate) a: PortId,
    pub(crate) b: PortId,
    pub(crate) out: PortId,
    pub(crate) f: fn(f64, f64) -> Option<f64>,
}

impl Op for CombineNumbers {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        if let Some(v) = (self.f)(e.num(self.a), e.num(self.b)) {
            e.set_num(self.out, v);
        }
    }
}

fn combine_numbers(b: &mut Builder, da: f64, db: f64, f: fn(f64, f64) -> Option<f64>) -> Box<dyn Op> {
    let mut op = CombineNumbers { a: b.in_float("number1", da), b: b.in_float("number2", db), out: b.out_number("result"), f };
    op.changed(b.e, 0); // both ops call their update once in the constructor
    Box::new(op)
}

pub fn sum(b: &mut Builder) -> Box<dyn Op> {
    // if (!isNaN(v)) result.set(v || 0)
    combine_numbers(b, 0.0, 0.0, |x, y| {
        let v = x + y;
        if v.is_nan() { None } else { Some(v) }
    })
}

pub fn multiply(b: &mut Builder) -> Box<dyn Op> {
    combine_numbers(b, 1.0, 1.0, |x, y| Some(x * y))
}
