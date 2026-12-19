//! Ops.Number.RouteNumber

use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::js::round_half_up;

struct RouteNumber {
    index: PortId,
    value: PortId,
    default: PortId,
    only_one: PortId,
    outs: Vec<PortId>,
    last: Option<usize>,
}

pub fn route_number(b: &mut Builder) -> Box<dyn Op> {
    let mut op = RouteNumber {
        index: b.in_float("Index", 0.0),
        value: b.in_float("Value", 1.0),
        default: b.in_float("Default Value", 0.0),
        only_one: b.in_bool("Set inactive to default", false),
        outs: vec![],
        last: None,
    };
    op.outs = (0..10).map(|i| b.out_number(&format!("Index {i} Value"))).collect();
    op.set_defaults(b.e);
    Box::new(op)
}

impl RouteNumber {
    fn set_defaults(&mut self, e: &mut Engine) {
        let d = e.num(self.default);
        for &o in &self.outs {
            e.set_num(o, d);
        }
        self.update(e);
    }
    fn update(&mut self, e: &mut Engine) {
        // Math.round, clamp 0..9 (NaN stays NaN in JS and indexes nothing)
        let i = round_half_up(e.num(self.index)).max(0.0).min(9.0);
        if i.is_nan() {
            return;
        }
        let i = i as usize;
        if e.bool(self.only_one) {
            if let Some(l) = self.last.filter(|&l| l != i) {
                let d = e.num(self.default);
                e.set_num(self.outs[l], d);
            }
        }
        let v = e.num(self.value);
        e.set_num(self.outs[i], v);
        self.last = Some(i);
    }
}

impl Op for RouteNumber {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.index || p == self.value {
            self.update(e);
        } else if p == self.default {
            self.set_defaults(e);
        } else if p == self.only_one && e.bool(self.only_one) {
            self.set_defaults(e);
            self.update(e);
        }
    }
}
