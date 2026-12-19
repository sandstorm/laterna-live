//! Ops.Trigger.TimedSequence

use std::rc::Rc;
use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::js::round_half_up;

struct TimedSequence {
    current: PortId,
    overwrite_time: PortId,
    trigger_always: PortId,
    current_key_time: PortId,
    out_current: PortId,
    triggers: Vec<PortId>,
}

pub fn timed_sequence(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exe");
    let current = b.in_float("current", 0.0);
    let overwrite_time = b.in_bool("overwriteTime", false);
    // ignoreInSubPatch only matters in the editor (op.patch.gui)
    b.in_bool("ignoreInSubPatch", false);
    let trigger_always = b.out_trigger("triggerAlways");
    // "Names" lists the titles of the linked ops (strings); array ports here carry numbers
    // only and nothing downstream renders them, so it stays empty
    let names = b.out_array("Names");
    b.e.set(names, Value::Arr(Rc::new(vec![])));
    let current_key_time = b.out_number("currentKeyTime");
    let out_current = b.out_number("Current");
    let triggers = (0..32).map(|i| b.out_trigger(&format!("trigger {}", i))).collect();
    Box::new(TimedSequence { current, overwrite_time, trigger_always, current_key_time, out_current, triggers })
}

impl Op for TimedSequence {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let out_index = round_half_up(e.num(self.current) - 0.5);
        if let Some(a) = e.animated.iter().find(|a| a.port == self.current) {
            let time = e.timer.time();
            // anim.getKey(time): the last key at or before `time` (the first one before all keys)
            let time_off = a.anim.keys().iter().take_while(|k| k.time <= time).last().or(a.anim.keys().first()).map(|k| k.time).unwrap_or(0.0);
            e.set_num(self.current_key_time, time - time_off);
            if e.bool(self.overwrite_time) {
                // timer.overwriteTime: seen by ops that read the timer while the triggers run
                // and by animated ports not read yet in this frame (see TimeLineOverwrite)
                e.timer.overwrite(Some(e.num(self.current_key_time)));
            }
        }
        if out_index >= 0.0 && out_index < self.triggers.len() as f64 {
            e.set_num(self.out_current, out_index);
            e.trigger(self.triggers[out_index as usize]);
        }
        e.timer.overwrite(None);
        e.trigger(self.trigger_always);
    }
}
