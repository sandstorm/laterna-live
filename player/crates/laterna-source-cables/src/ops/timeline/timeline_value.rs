//! Ops.TimeLine.TimelineValue

use std::rc::Rc;
use crate::engine::{Builder, Engine, Op, PortId, Value};

struct TimelineValue {
    time: PortId,
    value: PortId,
    unit: PortId,
    result: PortId,
    arr: PortId,
    ended: PortId,
}

pub fn timeline_value(b: &mut Builder) -> Box<dyn Op> {
    let op = TimelineValue {
        time: b.in_float("Time", 0.0),
        value: b.in_float("Value", 0.0),
        unit: b.in_string("Unit", "Seconds"),
        result: b.out_number("Result"),
        arr: b.out_array("Anim Array"),
        ended: b.out_number("Anim Finished"),
    };
    b.animated(op.value); // animVal.setAnimated(true)
    Box::new(op)
}

impl TimelineValue {
    fn update(&mut self, e: &mut Engine) {
        let mut t = e.num(self.time);
        if e.get(self.unit).as_str() == "Frames" {
            t /= 30.0;
        }
        let Some(i) = e.anim_slot(self.value) else { return };
        let v = e.anim_value(i, t);
        let ended = e.animated[i].anim.has_ended(t);
        e.set_num(self.ended, if ended { 1.0 } else { 0.0 });
        e.set_num(self.result, v);
    }
}

impl Op for TimelineValue {
    fn patch_loaded(&mut self, e: &mut Engine) {
        if let Some(a) = e.animated.iter().find(|a| a.port == self.value) {
            let arr: Vec<f64> = a.anim.keys().iter().flat_map(|k| [k.time, k.value]).collect();
            e.set(self.arr, Value::Arr(Rc::new(arr)));
        }
    }
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.time || p == self.value {
            self.update(e);
        }
    }
}
