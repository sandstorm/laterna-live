//! Element-wise array maths through one function: Ops.Array.ArrayAbs, Ops.Array.Math.ArraySqrt / ArrayFloor /
//! ArrayCeil / ArrayFract / ArrayMax / ArrayMin / ArrayModulo / ArrayPow.

use crate::engine::{Builder, Op, Value};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::js::{js_max, js_min};

/// In -> Result element-wise, the output starting as an empty array; `null_out`: no input sets null
fn map1(b: &mut Builder, input: &'static str, output: &'static str, null_out: bool, f: fn(f64) -> f64) -> Box<dyn Op> {
    func(b, &[A(input), OA(output)], true, move |c, ev| match ev {
        Ev::Init => c.set_arr(1, vec![]),
        Ev::Change(0) => match nums(c, 0) {
            Some(a) => c.set_arr(1, a.iter().map(|x| f(*x)).collect()),
            None if null_out => c.setv(1, Value::None),
            None => {}
        },
        _ => {}
    })
}

pub fn array_abs(b: &mut Builder) -> Box<dyn Op> {
    map1(b, "In", "Result", false, f64::abs)
}

pub fn array_sqrt(b: &mut Builder) -> Box<dyn Op> {
    map1(b, "In", "Result", false, f64::sqrt)
}

pub fn array_floor(b: &mut Builder) -> Box<dyn Op> {
    map1(b, "In", "Result", true, f64::floor)
}

pub fn array_ceil(b: &mut Builder) -> Box<dyn Op> {
    map1(b, "In", "Result", true, f64::ceil)
}

pub fn array_fract(b: &mut Builder) -> Box<dyn Op> {
    map1(b, "In", "Result", true, |x| x.abs() % 1.0)
}

/// Array In + Value -> Array Out element-wise (ArrayMax / ArrayMin)
fn map_value(b: &mut Builder, f: fn(f64, f64) -> f64) -> Box<dyn Op> {
    func(b, &[A("Array In"), F("Value", 1.0), OA("Array Out")], true, move |c, ev| match ev {
        Ev::Init => c.set_arr(2, vec![]),
        Ev::Change(0 | 1) => {
            if let Some(a) = nums(c, 0) {
                let v = c.n(1);
                c.set_arr(2, a.iter().map(|x| f(*x, v)).collect());
            }
        }
        _ => {}
    })
}

pub fn array_max(b: &mut Builder) -> Box<dyn Op> {
    map_value(b, js_max)
}

pub fn array_min(b: &mut Builder) -> Box<dyn Op> {
    map_value(b, js_min)
}

/// Array In + Value -> Array Out element-wise; `twice`: set(null) before the new array
fn map_value_named(b: &mut Builder, ports: [&'static str; 3], default: f64, twice: bool, f: fn(f64, f64) -> f64) -> Box<dyn Op> {
    func(b, &[A(ports[0]), F(ports[1], default), OA(ports[2])], true, move |c, ev| match ev {
        Ev::Init => c.set_arr(2, vec![]),
        Ev::Change(0 | 1) => {
            if let Some(a) = nums(c, 0) {
                let v = c.n(1);
                let out = a.iter().map(|x| f(*x, v)).collect();
                if twice { c.setv(2, Value::None); }
                c.set_arr(2, out);
            }
        }
        _ => {}
    })
}

pub fn array_modulo(b: &mut Builder) -> Box<dyn Op> {
    map_value_named(b, ["Array In", "Value", "Array Out"], 2.0, false, |x, m| x % m)
}

pub fn array_pow(b: &mut Builder) -> Box<dyn Op> {
    map_value_named(b, ["Array in", "Pow factor", "Array out"], 1.0, true, |x, p| x.powf(if p < 0.0 { 0.0 } else { p }))
}
