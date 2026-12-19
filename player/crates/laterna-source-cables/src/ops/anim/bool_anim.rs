//! Ops.Anim.BoolAnim

use laterna_algo_keyframes::{Anim, Loop, easing};
use crate::engine::{Builder, Engine, Op, PortId};
use super::cables_anim::{easing_from_string, easing_port, new_anim, set_key};

struct BoolAnim {
    exe: PortId,
    bool_in: PortId,
    easing: PortId,
    duration: PortId,
    dir: PortId,
    value_false: PortId,
    value_true: PortId,
    next: PortId,
    value: PortId,
    finished: PortId,
    finished_trigger: PortId,
    anim: Anim,
    ease: u32,
    /// CABLES.now() at construction, seconds
    start_time: f64,
}

pub fn bool_anim(b: &mut Builder) -> Box<dyn Op> {
    let anim = new_anim(b);
    let exe = b.in_trigger("exe");
    let bool_in = b.in_float("bool", 0.0);
    let easing = easing_port(b);
    let duration = b.in_float("duration", 0.25);
    let dir = b.in_string("Direction", "Both");
    let value_false = b.in_float("value false", 0.0);
    let value_true = b.in_float("value true", 1.0);
    let next = b.out_trigger("trigger");
    let value = b.out_number("value");
    let finished = b.out_number("finished");
    let finished_trigger = b.out_trigger("Finished Trigger");
    let start_time = b.e.now;
    let mut op = BoolAnim { exe, bool_in, easing, duration, dir, value_false, value_true, next, value, finished, finished_trigger, anim, ease: easing::LINEAR, start_time };
    op.set_anim(b.e);
    Box::new(op)
}

impl BoolAnim {
    fn set_anim(&mut self, e: &mut Engine) {
        let dir = e.get(self.dir).as_str();
        // "Animate Both" is the old name of "Both"; both behave the same below
        e.set_num(self.finished, 0.0);
        let now = e.now - self.start_time;
        let old = self.anim.value_at(now);
        let mut keys = vec![];
        set_key(&mut keys, now, old, self.ease);
        let dur = e.num(self.duration);
        if !e.bool(self.bool_in) {
            let v = e.num(self.value_false);
            set_key(&mut keys, if dir != "Only True" { now + dur } else { now }, v, self.ease);
        } else {
            let v = e.num(self.value_true);
            set_key(&mut keys, if dir != "Only False" { now + dur } else { now }, v, self.ease);
        }
        self.anim = Anim::new(keys, Loop::Off);
    }
}

impl Op for BoolAnim {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.easing {
            // createPort without a callback: only the default easing for new keys changes
            self.ease = easing_from_string(&e.get(self.easing).as_str());
        } else if p == self.dir || p == self.bool_in || p == self.value_false || p == self.value_true || p == self.duration {
            self.set_anim(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p != self.exe {
            return;
        }
        let t = e.now - self.start_time;
        let v = self.anim.value_at(t);
        e.set_num(self.value, v);
        if self.anim.has_ended(t) {
            if !e.bool(self.finished) {
                e.trigger(self.finished_trigger);
            }
            e.set_num(self.finished, 1.0);
        }
        e.trigger(self.next);
    }
}
