//! Ops built on multi-ports (op.inMultiPort2 / outMultiPort2): a variable number of sub-ports
//! "<name>_0" ... whose last one is the editor's "add port" and not part of the port's value.
//!
//! The multi-port's onChange runs when a sub-port changes or a sub-port's links change, and once at
//! load when the file asks for more sub-ports than the minimum (checkNum adds them).

use crate::engine::{Builder, Dir, Engine, Kind, Op, PortId, Value};

/// the sub-ports of a multi-port, the "add port" included
pub(crate) struct Multi {
    pub(crate) subs: Vec<PortId>,
    /// more sub-ports than the minimum were created (checkNum fired onChange at load)
    pub(crate) grew: bool,
}

impl Multi {
    pub(crate) fn new(b: &mut Builder, name: &str, dir: Dir, kind: Kind, min: usize) -> Multi {
        let subs = b.multi_port2(name, dir, kind, min);
        let grew = subs.len() > min;
        Multi { subs, grew }
    }
    /// port.get(): all sub-ports but the add port
    pub(crate) fn ports(&self) -> &[PortId] {
        &self.subs[..self.subs.len().saturating_sub(1)]
    }
    pub(crate) fn index(&self, p: PortId) -> Option<usize> {
        self.subs.iter().position(|s| *s == p)
    }
}

/// JS truthiness of a port value
pub(crate) fn truthy(v: &Value) -> bool {
    match v {
        Value::None => false,
        Value::Num(n) => *n != 0.0 && !n.is_nan(),
        Value::Bool(b) => *b,
        Value::Str(s) => !s.is_empty(),
        _ => true,
    }
}

/// An op whose result is recomputed by `update` when the multi-port (or one of `extra`) changes.
pub(crate) struct MultiOp {
    pub(crate) multi: Multi,
    pub(crate) extra: Vec<PortId>,
    pub(crate) outs: Vec<PortId>,
    pub(crate) update: fn(&MultiOp, &mut Engine),
}

impl Op for MultiOp {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if self.multi.index(p).is_some() || self.extra.contains(&p) {
            (self.update)(self, e);
        }
    }
    fn link_changed(&mut self, e: &mut Engine, p: PortId) {
        if self.multi.index(p).is_some() {
            (self.update)(self, e);
        }
    }
    fn values_set(&mut self, e: &mut Engine) {
        if self.multi.grew {
            (self.update)(self, e);
        }
    }
}

pub(crate) fn multi_op(multi: Multi, extra: Vec<PortId>, outs: Vec<PortId>, update: fn(&MultiOp, &mut Engine)) -> Box<dyn Op> {
    Box::new(MultiOp { multi, extra, outs, update })
}

/// Math.ceil(Math.min(n - 1, Math.max(0, index)))
fn switch_index(o: &MultiOp, e: &Engine) -> usize {
    let n = o.multi.ports().len() as f64;
    let i = e.num(o.extra[0]);
    let i = if i.is_nan() { f64::NAN } else { (n - 1.0).min(0f64.max(i)).ceil() };
    if i.is_nan() || i < 0.0 { 0 } else { i as usize }
}

pub(crate) fn switch_op(b: &mut Builder, multi: &str, kind: Kind, out: &str) -> (Multi, PortId, PortId, PortId) {
    let index = b.in_float("Index", 0.0);
    let m = Multi::new(b, multi, Dir::In, kind, 2);
    let result = match kind {
        Kind::String => b.out_string(out),
        Kind::Array => b.out_array(out),
        _ => b.out_number(out),
    };
    let num = b.out_number("Num Values");
    (m, index, result, num)
}

pub(crate) fn switch_update(o: &MultiOp, e: &mut Engine) {
    let i = switch_index(o, e);
    let v = o.multi.ports().get(i).map(|p| e.get(*p).clone()).unwrap_or(Value::None);
    e.set(o.outs[0], v);
    e.set_num(o.outs[1], o.multi.ports().len() as f64);
}
