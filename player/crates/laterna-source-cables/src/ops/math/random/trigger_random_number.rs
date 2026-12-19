//! Ops.Math.TriggerRandomNumber_v2

use crate::engine::{Builder, Engine, MAX_TRIES, Op, PortId};
use crate::ops::boolean::BoolIn;
use crate::ops::func::P::*;
use crate::ops::func::{Cx, Ev, func};

struct TriggerRandomNumberV2 {
    min: PortId,
    max: PortId,
    out_trig: PortId,
    result: PortId,
    integer: BoolIn,
    no_dupe: PortId,
    /// v3 regenerates on Generate and Integer only, not on min/max changes
    v3: bool,
}

pub fn trigger_random_number_v2(b: &mut Builder) -> Box<dyn Op> {
    trigger_random_number(b, false)
}

pub fn trigger_random_number_v3(b: &mut Builder) -> Box<dyn Op> {
    trigger_random_number(b, true)
}

fn trigger_random_number(b: &mut Builder, v3: bool) -> Box<dyn Op> {
    b.in_trigger("Generate");
    let mut op = TriggerRandomNumberV2 {
        min: b.in_float("min", 0.0),
        max: b.in_float("max", 1.0),
        out_trig: b.out_trigger("next"),
        result: b.out_number("result"),
        integer: BoolIn::new(b, "Integer", false),
        no_dupe: b.in_bool("No consecutive duplicates", false),
        v3,
    };
    op.gen(b.e);
    Box::new(op)
}

impl TriggerRandomNumberV2 {
    fn rand_int(&self, e: &mut Engine) -> f64 {
        let (min, max) = (e.num(self.min), e.num(self.max));
        (e.random.next() * (max - min + 1.0) + min).floor()
    }
    fn gen(&mut self, e: &mut Engine) {
        let (min, max) = (e.num(self.min), e.num(self.max));
        let mut r = e.random.next() * (max - min) + min;
        if e.bool(self.integer.port) {
            r = self.rand_int(e);
        }
        if min != max && max > min {
            for _ in 0..MAX_TRIES {
                if !(e.bool(self.no_dupe) && r == e.num(self.result)) {
                    break;
                }
                r = self.rand_int(e);
            }
        }
        e.set_num(self.result, r);
        e.trigger(self.out_trig);
    }
}

impl Op for TriggerRandomNumberV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.integer.port && !self.integer.changed(e) {
            return;
        }
        if p == self.integer.port || (!self.v3 && (p == self.min || p == self.max)) {
            self.gen(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        self.gen(e);
    }
}

pub fn trigger_random_number_v4(b: &mut Builder) -> Box<dyn Op> {
    let ports = [T("Generate"), F("min", 0.0), F("max", 1.0), OT("next"), ON("result", 0.0), B("Integer", false), B("No consecutive duplicates", false)];
    func(b, &ports, true, |c, ev| {
        if !matches!(ev, Ev::Init | Ev::Trigger(0) | Ev::Change(5)) {
            return;
        }
        let (min, max) = (c.n(1), c.n(2));
        let rand_int = |c: &mut Cx| (c.e.random.next() * (max - min + 1.0) + min).floor();
        let mut r = c.e.random.next() * (max - min) + min;
        if c.b(5) {
            r = rand_int(c);
        }
        if min != max && max > min {
            for _ in 0..MAX_TRIES {
                if !(c.b(6) && r == c.n(4)) {
                    break;
                }
                r = rand_int(c);
            }
        }
        c.set(4, r);
        c.trig(3);
    })
}
