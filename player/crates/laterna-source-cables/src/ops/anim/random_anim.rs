//! Ops.Anim.RandomAnim_v2

use laterna_algo_keyframes::{Anim, Loop, easing};
use crate::engine::{Builder, Engine, Op, PortId};
use super::cables_anim::{easing_from_string, easing_port, new_anim, set_key};

struct RandomAnimV2 {
    exe: PortId,
    min: PortId,
    max: PortId,
    duration: PortId,
    pause: PortId,
    next: PortId,
    result: PortId,
    looped: PortId,
    easing: PortId,
    anim: Anim,
    ease: u32,
    needs_reinit: bool,
    /// --- math2 --- old Ops.Anim.RandomAnim: seeded ("random seed" + counter * 100), no pause key when 0
    seed: Option<PortId>,
    counter: f64,
}

pub fn random_anim(b: &mut Builder) -> Box<dyn Op> {
    random_anim_impl(b, true)
}

pub fn random_anim_v2(b: &mut Builder) -> Box<dyn Op> {
    random_anim_impl(b, false)
}

fn random_anim_impl(b: &mut Builder, v1: bool) -> Box<dyn Op> {
    let exe = b.in_trigger("exe");
    let min = b.in_float("min", 0.0);
    let max = b.in_float("max", 1.0);
    let seed = if v1 { Some(b.in_float("random seed", 0.0)) } else { None };
    let duration = b.in_float("duration", 0.5);
    let pause = b.in_float("pause between", 0.0);
    let next = b.out_trigger("Next");
    let result = b.out_number("result");
    let looped = b.out_trigger("Looped");
    let anim = new_anim(b);
    let easing = easing_port(b);
    Box::new(RandomAnimV2 { exe, min, max, duration, pause, next, result, looped, easing, anim, ease: easing::LINEAR, needs_reinit: true, seed, counter: 0.0 })
}

impl RandomAnimV2 {
    fn get_random(&self, e: &mut Engine) -> f64 {
        let min = e.num(self.min);
        let r = if self.seed.is_some() { e.seeded_random() } else { e.random.next() };
        r * (e.num(self.max) - min) + min
    }
    fn reinit(&mut self, e: &mut Engine) {
        if let Some(seed) = self.seed {
            e.random_seed = e.num(seed) + self.counter * 100.0;
        }
        let v = self.get_random(e);
        self.init(e, v);
        self.needs_reinit = false;
    }
    fn init(&mut self, e: &mut Engine, v: f64) {
        let now = e.now;
        let pause = e.num(self.pause);
        let mut keys = vec![];
        set_key(&mut keys, now, v, self.ease);
        if self.seed.is_none() || pause != 0.0 {
            set_key(&mut keys, now + pause, v, self.ease);
        }
        let r = self.get_random(e);
        set_key(&mut keys, e.num(self.duration) + now + pause, r, self.ease);
        self.anim = Anim::new(keys, Loop::Off);
    }
}

impl Op for RandomAnimV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.easing {
            self.ease = easing_from_string(&e.get(self.easing).as_str());
            self.reinit(e);
        } else if p == self.min || p == self.max || p == self.pause || p == self.duration || Some(p) == self.seed {
            self.needs_reinit = true;
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p != self.exe {
            return;
        }
        if self.needs_reinit {
            self.reinit(e);
        }
        let t = e.now;
        let v = self.anim.value_at(t);
        if self.anim.has_ended(t) {
            self.counter += 1.0;
            self.init(e, v);
            e.trigger(self.looped);
        }
        e.set_num(self.result, v);
        e.trigger(self.next);
    }
}
