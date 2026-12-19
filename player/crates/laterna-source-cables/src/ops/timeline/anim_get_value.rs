//! Ops.TimeLine.AnimGetValue

use crate::engine::{AnimRef, Builder, Engine, Op, PortId, Value};

struct AnimGetValue {
    anim: PortId,
    time: PortId,
    value: PortId,
    loop_index: PortId,
}

pub fn anim_get_value(b: &mut Builder) -> Box<dyn Op> {
    Box::new(AnimGetValue { anim: b.in_object("Anim"), time: b.in_float("Time", 0.0), value: b.out_number("Value"), loop_index: b.out_number("Loop") })
}

impl Op for AnimGetValue {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        // inAnim.get() || new CABLES.Anim(): an empty anim plays 0
        let t = e.num(self.time);
        let slot = match e.get(self.anim) {
            Value::Obj(o) => o.downcast_ref::<AnimRef>().map(|r| r.0),
            _ => None,
        }
        .and_then(|p| e.anim_slot(p));
        let (v, l) = match slot {
            Some(i) => (e.anim_value(i, t), e.animated[i].anim.loop_index(t)),
            None => (0.0, 0.0),
        };
        e.set_num(self.value, v);
        e.set_num(self.loop_index, l);
    }
}
