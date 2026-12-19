//! SwitchStringBoolean (legacy)

use crate::engine::{Builder, Engine, Op, PortId};

struct SwitchStringBoolean {
    cond: PortId,
    t: PortId,
    f: PortId,
    out: PortId,
}

pub fn switch_string_boolean(b: &mut Builder) -> Box<dyn Op> {
    let cond = b.in_bool("Boolean", false);
    let t = b.in_string("True", "Yes");
    let f = b.in_string("False", "No");
    let out = b.out_string("Result");
    let op = SwitchStringBoolean { cond, t, f, out };
    op.update(b.e);
    Box::new(op)
}

impl SwitchStringBoolean {
    fn update(&self, e: &mut Engine) {
        let src = if e.get(self.cond).truthy() { self.t } else { self.f };
        let v = e.get(src).clone();
        e.set(self.out, v);
    }
}

impl Op for SwitchStringBoolean {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        self.update(e);
    }
}
