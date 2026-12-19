//! Ops.Trigger.Repeat_v2

use crate::engine::{Builder, Engine, Op, PortId};

struct RepeatV2 {
    num: PortId,
    dir: PortId,
    next: PortId,
    idx: PortId,
}

pub fn repeat_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Execute");
    Box::new(RepeatV2 {
        num: b.in_float("Repeats", 5.0),
        dir: b.in_string("Direction", "Forward"),
        next: b.out_trigger("Next"),
        idx: b.out_number("index"),
    })
}

impl Op for RepeatV2 {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let max = e.num(self.num).floor();
        if e.get(self.dir).as_str() == "Forward" {
            let mut i = 0.0;
            while i < max {
                e.set_num(self.idx, i);
                e.trigger(self.next);
                i += 1.0;
            }
        } else {
            let mut i = max - 1.0;
            while i > -1.0 {
                e.set_num(self.idx, i);
                e.trigger(self.next);
                i -= 1.0;
            }
        }
    }
}
