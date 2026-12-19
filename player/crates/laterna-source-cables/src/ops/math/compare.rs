//! Ops.Math.Compare.*: comparisons with 0/1 results.

use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::Registry;
use crate::ops::boolean::bool_num;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::js::{js_max, js_min, to_int32};
use crate::ops::math::arithmetic::{binary, CombineNumbers};

pub fn is_even(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("number1", 0.0), ON("result", 0.0)], true, |c, ev| {
        if ev == Ev::Init || ev.changed(&[0]) {
            let r = to_int32(c.n(0)) & 1 == 0;
            c.set_bool(1, r);
        }
    })
}

pub fn greater_or_equals(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[ON("result", 0.0), F("number1", 0.0), F("number2", 0.0)], false, |c, ev| {
        if matches!(ev, Ev::Change(1 | 2) | Ev::Link(1 | 2)) {
            let r = c.n(1) >= c.n(2);
            c.set_bool(0, r);
        }
    })
}

pub fn between_equals(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Value", 2.0), F("Range 1", 1.0), F("Range 2", 3.0), ON("Result", 0.0)], true, |c, ev| {
        if ev == Ev::Init || ev.changed(&[0, 1, 2]) {
            let (v, a, z) = (c.n(0), c.n(1), c.n(2));
            c.set_bool(3, v >= js_min(a, z) && v <= js_max(a, z));
        }
    })
}

pub fn compare_numbers(b: &mut Builder) -> Box<dyn Op> {
    let ports = [F("Value in", 0.0), S("Comparison mode", ">"), F("Condition value", 1.0), F("Max", 1.0), ON("Result", 0.0)];
    let mut mode = String::from(">");
    func(b, &ports, true, move |c, ev| {
        if ev == Ev::Init || ev.changed(&[1]) {
            let m = c.s(1);
            if [">", "<", ">=", "<=", "==", "!=", "><", ">=<"].contains(&m.as_str()) {
                mode = m;
            }
        } else if !ev.changed(&[0, 2, 3]) {
            return;
        }
        let (a, x, y) = (c.n(0), c.n(2), c.n(3));
        let r = match mode.as_str() {
            ">" => a > x,
            "<" => a < x,
            ">=" => a >= x,
            "<=" => a <= x,
            "==" => a == x,
            "!=" => a != x,
            "><" => a > js_min(x, y) && a < js_max(x, y),
            _ => a >= js_min(x, y) && a <= js_max(x, y),
        };
        c.set_bool(4, r);
    })
}

pub fn if_between_then(b: &mut Builder) -> Box<dyn Op> {
    let ports = [T("exe"), F("number", 0.0), F("min", 0.0), F("max", 1.0), OT("then"), OT("else"), ON("bs between", 0.0)];
    func(b, &ports, false, |c, ev| {
        if ev == Ev::Trigger(0) {
            let n = c.n(1);
            let between = n >= c.n(2) && n < c.n(3);
            c.set_bool(6, between);
            c.trig(if between { 4 } else { 5 });
        }
    })
}

// Ops.Math.Compare.GreaterThan / LessThan / Between ------------------------------------------------

pub fn greater_than(b: &mut Builder) -> Box<dyn Op> {
    binary(b, ["number1", "number2"], 0.0, 0.0, false, |x, y| Some(bool_num(x > y)))
}

pub fn less_than(b: &mut Builder) -> Box<dyn Op> {
    binary(b, ["number1", "number2"], 0.0, 0.0, true, |x, y| Some(bool_num(x < y)))
}

struct Between {
    value: PortId,
    n1: PortId,
    n2: PortId,
    result: PortId,
}

pub fn between(b: &mut Builder) -> Box<dyn Op> {
    let mut op = Between { value: b.in_float("value", 2.0), n1: b.in_float("number1", 1.0), n2: b.in_float("number2", 3.0), result: b.out_number("result") };
    op.changed(b.e, 0);
    Box::new(op)
}

impl Op for Between {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let (v, a, c) = (e.num(self.value), e.num(self.n1), e.num(self.n2));
        e.set_num(self.result, bool_num(v > js_min(a, c) && v < js_max(a, c)));
    }
}

pub fn equals(b: &mut Builder) -> Box<dyn Op> {
    let mut op = CombineNumbers { a: b.in_float("number1", 1.0), b: b.in_float("number2", 1.0), out: b.out_number("result"), f: |x, y| Some(if x == y { 1.0 } else { 0.0 }) };
    op.changed(b.e, 0);
    Box::new(op)
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Math.Compare.Between", between);
    r.insert("Ops.Math.Compare.BetweenEquals", between_equals);
    r.insert("Ops.Math.Compare.CompareNumbers", compare_numbers);
    r.insert("Ops.Math.Compare.Equals", equals);
    r.insert("Ops.Math.Compare.GreaterOrEquals", greater_or_equals);
    r.insert("Ops.Math.Compare.GreaterThan", greater_than);
    r.insert("Ops.Math.Compare.IfBetweenThen", if_between_then);
    r.insert("Ops.Math.Compare.IsEven", is_even);
    r.insert("Ops.Math.Compare.LessThan", less_than);
}
