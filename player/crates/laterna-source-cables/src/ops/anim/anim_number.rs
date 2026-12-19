//! Ops.Anim.AnimNumber

use laterna_algo_keyframes::{Anim, Loop, easing};
use crate::engine::{Builder, Engine, Op, PortId};
use super::cables_anim::{easing_from_string, easing_port, new_anim, set_key};

struct AnimNumber {
    exe: PortId,
    value: PortId,
    duration: PortId,
    next: PortId,
    result: PortId,
    finished: PortId,
    easing: PortId,
    anim: Anim,
    ease: u32,
    /// performance.now() of the last exe, ms
    last_time: f64,
    first_time: bool,
    /// the key holding the `triggerFinished` callback: (time, already triggered)
    cb_key: Option<(f64, bool)>,
}

pub fn anim_number(b: &mut Builder) -> Box<dyn Op> {
    let exe = b.in_trigger("exe");
    let value = b.in_float("Value", 0.0);
    let duration = b.in_float("duration", 0.0);
    let next = b.out_trigger("Next");
    let result = b.out_number("result");
    let finished = b.out_trigger("Finished");
    // duration.set(0.5) before its onChange is assigned
    b.e.ports[duration].value = crate::engine::Value::Num(0.5);
    let anim = new_anim(b);
    let easing = easing_port(b);
    Box::new(AnimNumber { exe, value, duration, next, result, finished, easing, anim, ease: easing::LINEAR, last_time: 0.0, first_time: true, cb_key: None })
}

impl AnimNumber {
    /// anim.getValue(t), including the key callback (fires once when the time reaches its key)
    fn value_at(&mut self, e: &mut Engine, t: f64) -> f64 {
        if self.anim.keys().is_empty() {
            return 0.0;
        }
        if let Some((kt, done)) = self.cb_key.as_mut() {
            if !*done && t >= *kt {
                *done = true;
                e.trigger(self.finished);
            }
        }
        self.anim.value_at(t)
    }
    fn init(&mut self, e: &mut Engine) {
        let now = e.now;
        // anim.clear(now): keep the current value as the first key
        let v = self.value_at(e, now);
        self.cb_key = None;
        let mut keys = vec![];
        set_key(&mut keys, now, v, self.ease);
        if self.first_time {
            set_key(&mut keys, now, e.num(self.value), self.ease);
        }
        let t = e.num(self.duration) + now;
        set_key(&mut keys, t, e.num(self.value), self.ease);
        self.anim = Anim::new(keys, Loop::Off);
        self.cb_key = Some((t, false));
        self.first_time = false;
    }
}

impl Op for AnimNumber {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.easing {
            self.ease = easing_from_string(&e.get(self.easing).as_str());
            self.init(e);
        } else if p == self.duration || p == self.value {
            self.init(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p != self.exe {
            return;
        }
        let now_ms = e.now * 1000.0;
        if now_ms - self.last_time > 300.0 {
            self.first_time = true;
            self.init(e);
        }
        self.last_time = now_ms;
        let v = self.value_at(e, e.now);
        e.set_num(self.result, v);
        e.trigger(self.next);
    }
}
