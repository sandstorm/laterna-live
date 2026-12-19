//! Ops.Anim.SimpleAnim_v2

use laterna_algo_keyframes::{Anim, Loop, easing};
use crate::engine::{Builder, Engine, Op, PortId};
use super::cables_anim::{easing_from_string, easing_port, new_anim, set_key};

struct SimpleAnimV2 {
    exe: PortId,
    reset: PortId,
    rewind: PortId,
    start: PortId,
    end: PortId,
    duration: PortId,
    looping: PortId,
    wait_for_reset: PortId,
    next: PortId,
    result: PortId,
    finished: PortId,
    finished_trigger: PortId,
    easing: PortId,
    anim: Anim,
    ease: u32,
    resetted: bool,
    /// easing the keys were last set to (-1: none yet)
    current_easing: i64,
    /// --- math2 --- old Ops.Anim.SimpleAnim: looping leaves key 2 alone, finished also fires while looping
    v1: bool,
}

pub fn simple_anim(b: &mut Builder) -> Box<dyn Op> {
    simple_anim_impl(b, true)
}

pub fn simple_anim_v2(b: &mut Builder) -> Box<dyn Op> {
    simple_anim_impl(b, false)
}

fn simple_anim_impl(b: &mut Builder, v1: bool) -> Box<dyn Op> {
    let exe = b.in_trigger("exe");
    let reset = b.in_trigger("reset");
    let rewind = b.in_trigger("rewind");
    let start = b.in_float("start", 0.0);
    let end = b.in_float("end", 1.0);
    let duration = b.in_float("duration", 0.5);
    let looping = b.in_float("loop", 0.0);
    let wait_for_reset = b.in_float("Wait for Reset", 1.0);
    let next = b.out_trigger("Next");
    let result = b.out_number("result");
    let finished = b.out_number("finished");
    let finished_trigger = b.out_trigger("Finished Trigger");
    let anim = new_anim(b);
    let easing = easing_port(b);
    let mut op = SimpleAnimV2 { exe, reset, rewind, start, end, duration, looping, wait_for_reset, next, result, finished, finished_trigger, easing, anim, ease: easing::LINEAR, resetted: false, current_easing: -1, v1 };
    op.init(b.e);
    Box::new(op)
}

impl SimpleAnimV2 {
    fn init(&mut self, e: &mut Engine) {
        let mut k = self.anim.keys().to_vec();
        if k.len() != 3 {
            for t in [0.0, 1.0, 2.0] {
                set_key(&mut k, t, 0.0, self.ease);
            }
        }
        // the keys are edited in place, without re-sorting (as in the JS)
        let now = e.now;
        let set_easing = self.ease as i64 != self.current_easing;
        k[0].time = now;
        k[0].value = e.num(self.start);
        k[1].time = e.num(self.duration) + now;
        k[1].value = e.num(self.end);
        let keep2 = self.v1 && e.bool(self.looping);
        if !keep2 {
            k[2].time = k[1].time;
            k[2].value = k[1].value;
        }
        if set_easing {
            for key in k.iter_mut().take(if keep2 { 2 } else { 3 }) {
                key.easing = self.ease;
            }
        }
        let looping = if e.bool(self.looping) { Loop::Repeat } else { Loop::Off };
        self.anim = self.anim.with_keys(k).with_looping(looping);
        e.set_num(self.finished, 0.0);
        self.current_easing = self.ease as i64;
    }
}

impl Op for SimpleAnimV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.easing {
            self.ease = easing_from_string(&e.get(self.easing).as_str());
            self.init(e);
        } else if p == self.looping || p == self.duration {
            self.init(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.reset {
            self.resetted = true;
            self.init(e);
        } else if p == self.rewind {
            let (now, start) = (e.now, e.num(self.start));
            let mut keys = self.anim.keys().to_vec();
            for k in keys.iter_mut() {
                k.time = now;
                k.value = start;
            }
            self.anim = self.anim.with_keys(keys);
            e.set_num(self.result, start);
        } else if p == self.exe {
            if e.bool(self.wait_for_reset) && !self.resetted {
                let s = e.num(self.start);
                e.set_num(self.result, s);
                e.trigger(self.next);
                return;
            }
            let t = e.now;
            let v = self.anim.value_at(t);
            e.set_num(self.result, v);
            if self.anim.has_ended(t) && (self.v1 || !e.bool(self.looping)) {
                if !e.bool(self.finished) {
                    e.trigger(self.finished_trigger);
                }
                e.set_num(self.finished, 1.0);
            }
            e.trigger(self.next);
        }
    }
}
