//! =============================================================================================
//! Ops.Gl.Phong.ResetLights

use crate::engine::{Builder, Engine, Op, PortId};

struct ResetLights {
    reset: PortId,
    next: PortId,
}

pub fn reset_lights(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Trigger In");
    let reset = b.in_bool("Reset Lights", true);
    let next = b.out_trigger("Trigger Out");
    Box::new(ResetLights { reset, next })
}

impl Op for ResetLights {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if e.bool(self.reset) {
            let old = std::mem::take(&mut e.cgl.light_stack);
            e.trigger(self.next);
            e.cgl.light_stack = old;
            return;
        }
        e.trigger(self.next);
    }
}
