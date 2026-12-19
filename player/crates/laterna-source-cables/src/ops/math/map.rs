//! Ops.Math.*: mapping, clamping, interpolation and easing.

use laterna_algo_keyframes::{Anim, easing, Loop};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::Registry;
use crate::ops::anim::{easing_from_string, set_key};
use crate::ops::func::P::*;
use crate::ops::func::func;
use crate::ops::js::{js_max, js_min};

// Ops.Math.MapRange --------------------------------------------------------------------------------

struct MapRange {
    v: PortId,
    old_min: PortId,
    old_max: PortId,
    new_min: PortId,
    new_max: PortId,
    easing: PortId,
    clamp: PortId,
    result: PortId,
    do_clamp: bool,
    ease: u8,
}

pub fn map_range(b: &mut Builder) -> Box<dyn Op> {
    let mut op = MapRange {
        v: b.in_float("value", 0.0),
        old_min: b.in_float("old min", 0.0),
        old_max: b.in_float("old max", 1.0),
        new_min: b.in_float("new min", 0.0),
        new_max: b.in_float("new max", 1.0),
        easing: b.in_string("Easing", "Linear"),
        clamp: b.in_bool("Clamp", true),
        result: b.out_number("result"),
        do_clamp: true,
        ease: 0,
    };
    op.exec(b.e); // exec() in the constructor
    Box::new(op)
}

impl MapRange {
    fn exec(&mut self, e: &mut Engine) {
        let (n_min, n_max) = (e.num(self.new_min), e.num(self.new_max));
        let (o_min, o_max) = (e.num(self.old_min), e.num(self.old_max));
        let mut x = e.num(self.v);

        if self.do_clamp {
            if x >= js_max(o_max, o_min) {
                e.set_num(self.result, n_max);
                return;
            } else if x <= js_min(o_max, o_min) {
                e.set_num(self.result, n_min);
                return;
            }
        }

        let old_min = js_min(o_min, o_max);
        let old_max = js_max(o_min, o_max);
        let reverse_input = old_min != o_min;
        let new_min = js_min(n_min, n_max);
        let new_max = js_max(n_min, n_max);
        let reverse_output = new_min != n_min;

        let portion = if reverse_input {
            (old_max - x) * (new_max - new_min) / (old_max - old_min)
        } else {
            (x - old_min) * (new_max - new_min) / (old_max - old_min)
        };
        let r = if reverse_output { new_max - portion } else { portion + new_min };

        let out = match self.ease {
            0 => r,
            1 => {
                x = js_max(0.0, js_min(1.0, (r - n_min) / (n_max - n_min)));
                n_min + x * x * (3.0 - 2.0 * x) * (n_max - n_min)
            }
            _ => {
                x = js_max(0.0, js_min(1.0, (r - n_min) / (n_max - n_min)));
                n_min + x * x * x * (x * (x * 6.0 - 15.0) + 10.0) * (n_max - n_min)
            }
        };
        e.set_num(self.result, out);
    }
}

impl Op for MapRange {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.easing {
            // only selects the curve; the next value change uses it
            self.ease = match e.get(p).as_str().as_str() {
                "Smoothstep" => 1,
                "Smootherstep" => 2,
                _ => 0,
            };
            return;
        }
        if p == self.clamp {
            self.do_clamp = e.bool(p);
        }
        self.exec(e);
    }
}

// Ops.Math.Clamp -----------------------------------------------------------------------------------

struct Clamp {
    val: PortId,
    min: PortId,
    max: PortId,
    ignore: PortId,
    result: PortId,
}

pub fn clamp(b: &mut Builder) -> Box<dyn Op> {
    // no exec() in the constructor: the result stays 0 until an input changes
    Box::new(Clamp {
        val: b.in_float("val", 0.5),
        min: b.in_float("min", 0.0),
        max: b.in_float("max", 1.0),
        ignore: b.in_bool("ignore outside values", false),
        result: b.out_number("result"),
    })
}

impl Op for Clamp {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.ignore {
            return; // no onChange handler
        }
        let (v, lo, hi) = (e.num(self.val), e.num(self.min), e.num(self.max));
        if e.bool(self.ignore) && (v > hi || v < lo) {
            return;
        }
        e.set_num(self.result, js_min(js_max(v, lo), hi));
    }
}

// Ops.Math.Ease: a two-key anim (min,min) -> (max,max) evaluated at Value

struct Ease {
    val: PortId,
    min: PortId,
    max: PortId,
    result: PortId,
    easing: PortId,
    anim: Anim,
}

pub fn ease(b: &mut Builder) -> Box<dyn Op> {
    let val = b.in_float("Value", 0.0);
    let min = b.in_float("Min", 0.0);
    let max = b.in_float("Max", 1.0);
    let result = b.out_number("Result");
    let easing = b.in_string("Easing", "linear"); // anim.createPort(op, "Easing", ..)
    let mut keys = vec![];
    set_key(&mut keys, 0.0, 0.0, easing::LINEAR);
    set_key(&mut keys, 1.0, 1.0, easing::LINEAR);
    let anim = Anim::new(keys, Loop::Off);
    Box::new(Ease { val, min, max, result, easing, anim })
}

impl Ease {
    fn update_min_max(&mut self, e: &mut Engine) {
        let (a, b) = (e.num(self.min), e.num(self.max));
        let (lo, hi) = (a.min(b), a.max(b));
        let mut k = self.anim.keys().to_vec();
        k[0].time = lo;
        k[0].value = lo;
        k[1].time = hi;
        k[1].value = hi;
        self.anim = self.anim.with_keys(k);
    }
}

impl Op for Ease {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.easing {
            let mut k = self.anim.keys().to_vec();
            k[0].easing = easing_from_string(&e.get(self.easing).as_str());
            self.anim = self.anim.with_keys(k);
        } else if p == self.min || p == self.max {
            self.update_min_max(e);
        } else if p == self.val {
            let v = self.anim.value_at(e.num(self.val));
            e.set_num(self.result, v);
        }
    }
    fn patch_loaded(&mut self, e: &mut Engine) {
        self.update_min_max(e);
    }
}

pub fn interpolate(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Value 1", 0.0), F("Value 2", 0.0), F("Percentage", 0.0), ON("Result", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1, 2]) {
            let r = (c.n(1) - c.n(0)) * c.n(2) + c.n(0);
            c.set(3, r);
        }
    })
}

pub fn index_fraction(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Number", 0.5), F("Index", 0.0), ON("Result", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1]) {
            let (val, idx) = (c.n(0), c.n(1));
            let r = if idx < val.floor() { 1.0 } else if idx > val.ceil() { 0.0 } else { val - val.floor() };
            c.set(2, r);
        }
    })
}

pub fn schlick_bias(b: &mut Builder) -> Box<dyn Op> {
    let bias = |x: f64, b: f64| x / ((1.0 / b - 2.0) * (1.0 - x) + 1.0);
    func(b, &[F("Value", 0.0), F("Gain", 0.5), F("Bias", 0.5), ON("Result", 0.0)], false, move |c, ev| {
        if ev.changed(&[0, 1, 2]) {
            let (gain, x) = (c.n(1), c.n(0));
            let r = if x < 0.5 { bias(x * 2.0, gain) / 2.0 } else { bias(x * 2.0 - 1.0, 1.0 - gain) / 2.0 + 0.5 };
            c.set(3, r);
        }
    })
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Math.Clamp", clamp);
    r.insert("Ops.Math.Ease", ease);
    r.insert("Ops.Math.IndexFraction", index_fraction);
    r.insert("Ops.Math.Interpolate", interpolate);
    r.insert("Ops.Math.MapRange", map_range);
    r.insert("Ops.Math.SchlickBias", schlick_bias);
}
