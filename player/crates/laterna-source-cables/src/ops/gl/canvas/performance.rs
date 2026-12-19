//! Ops.Gl.Performance

use crate::engine::{Builder, Engine, Op, PortId};

struct Performance {
    active: PortId,
    next: PortId,
    fps: PortId,
    frame_count: f64,
    /// Date.now() of the start of the current one-second window (0: not started)
    fps_start: f64,
}

pub fn performance(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exe");
    let active = b.in_bool("Active", true);
    b.in_bool("Visible", true);
    b.in_bool("Measure GPU", true);
    let next = b.out_trigger("childs");
    b.in_string("Position", "top");
    b.in_bool("Open", false);
    b.in_bool("Smooth Graph", true);
    b.in_float("Scale", 3.0);
    b.in_float("Size", 128.0);
    b.out_object("Canvas"); // the graph canvas of the overlay, which is not drawn here
    b.out_object("Count Per Second Data");
    let fps = b.out_number("FPS");
    Box::new(Performance { active, next, fps, frame_count: 0.0, fps_start: 0.0 })
}

impl Op for Performance {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if e.bool(self.active) {
            self.frame_count += 1.0;
            // Date.now() on the patch clock (the frame protocol's virtual Date.now)
            let now = 1_700_000_000_000.0 + e.now * 1000.0;
            if self.fps_start == 0.0 {
                self.fps_start = now;
            }
            if now - self.fps_start >= 1000.0 {
                e.set_num(self.fps, self.frame_count);
                self.frame_count = 0.0;
                self.fps_start = now;
            }
        }
        e.trigger(self.next);
    }
}
