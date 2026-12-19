//! Ops.Json.SwitchObject

use crate::engine::{Builder, Engine, Op, PortId};

struct SwitchObject {
    index: PortId,
    out: PortId,
    ports: Vec<PortId>,
}

pub fn switch_object(b: &mut Builder) -> Box<dyn Op> {
    let index = b.in_float("Object Index", 0.0);
    let out = b.out_object("object out");
    let ports = (0..8).map(|i| b.in_object(&format!("object port {i}"))).collect();
    Box::new(SwitchObject { index, out, ports })
}

impl SwitchObject {
    fn index_changed(&self, e: &mut Engine) {
        let i = e.num(self.index).floor().max(0.0).min(7.0) as usize;
        let v = e.get(self.ports[i]).clone();
        e.set(self.out, v);
    }
}

impl Op for SwitchObject {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.index {
            self.index_changed(e);
        } else if let Some(i) = self.ports.iter().position(|q| *q == p) {
            // `this.inputNum != inIndex.get()`
            if i as f64 == e.num(self.index) {
                let v = e.get(p).clone();
                e.set(self.out, v);
            }
        }
    }
    fn patch_loaded(&mut self, e: &mut Engine) {
        self.index_changed(e);
    }
}
