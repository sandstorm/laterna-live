use crate::engine::{Builder, Op};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn array_sin(b: &mut Builder) -> Box<dyn Op> {
    let ports = [A("array in"), S("Math function", "Sin"), OA("Array result"), F("Phase", 0.0), F("Frequency", 1.0), F("Amplitude", 1.0)];
    let mut cos = false;
    func(b, &ports, false, move |c, ev| {
        if ev == Ev::Change(1) {
            match c.s(1).as_str() { "Sin" => cos = false, "Cos" => cos = true, _ => {} }
        }
        if !ev.changed(&[0, 1, 3, 4, 5]) { return; }
        let Some(a) = nums(c, 0) else { return };
        let (amp, mul, pha) = (c.n(5), c.n(4), c.n(3));
        c.set_arr(2, a.iter().map(|x| amp * if cos { (x * mul + pha).cos() } else { (x * mul + pha).sin() }).collect());
    })
}
