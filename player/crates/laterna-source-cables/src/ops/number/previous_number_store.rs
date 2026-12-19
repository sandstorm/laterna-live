//! Ops.Number.PreviousNumberStore

use crate::engine::{Builder, Engine, Op, PortId};

struct PreviousNumberStore {
    val: PortId,
    current: PortId,
    previous: PortId,
    old: f64,
}

pub fn previous_number_store(b: &mut Builder) -> Box<dyn Op> {
    let val = b.in_float("Value", 0.0);
    let current = b.out_number("Current Value");
    let previous = b.out_number("Previous Value");
    Box::new(PreviousNumberStore { val, current, previous, old: 0.0 })
}

impl Op for PreviousNumberStore {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        e.set_num(self.previous, self.old);
        self.old = e.num(self.val);
        e.set_num(self.current, self.old);
    }
}
