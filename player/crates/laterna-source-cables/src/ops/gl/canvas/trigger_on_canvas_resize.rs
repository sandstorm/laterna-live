//! Ops.Gl.TriggerOnCanvasResize
//! The reference canvas gets its size once after the patch loaded (cgl "resize" before frame 1);
//! the native canvas keeps its size after that, so the op triggers once, before the first frame.

use crate::engine::{Builder, Engine, Op, PortId};

struct TriggerOnCanvasResize {
    resized: PortId,
    fired: bool,
}

pub fn trigger_on_canvas_resize(b: &mut Builder) -> Box<dyn Op> {
    let resized = b.out_trigger("Resized");
    b.before_frame();
    Box::new(TriggerOnCanvasResize { resized, fired: false })
}

impl Op for TriggerOnCanvasResize {
    fn before_frame(&mut self, e: &mut Engine, _now: f64) {
        if !self.fired {
            self.fired = true;
            e.trigger(self.resized);
        }
    }
}
