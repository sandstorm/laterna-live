//! Ops.TimeLine.Anim

use std::any::Any;
use std::rc::Rc;
use laterna_algo_keyframes::Loop;
use crate::engine::{AnimRef, Builder, Engine, Op, PortId, Value};

const LOOP_NAMES: [&str; 4] = ["Off", "Repeat", "Mirror", "Offset"];

/// An animated "Value" port whose Anim is the op's output; with "Clip" on it is also stored in
/// the patch variable "_clip<name>", which EASING_CLIP keys play (Engine::anim_value).
struct AnimOp {
    value: PortId,
    looping: PortId,
    clip: PortId,
    clip_name: PortId,
    out_anim: PortId,
    out_length_loop: PortId,
    out_length: PortId,
    anim: Rc<dyn Any>,
    loop_changed: bool,
    /// setTimeout(update, 500) after a clip name change
    due: Option<f64>,
}

pub fn anim(b: &mut Builder) -> Box<dyn Op> {
    let value = b.in_float("Value", 0.0);
    let looping = b.in_string("loop", LOOP_NAMES[0]);
    let clip = b.in_bool("Clip", false);
    let clip_name = b.in_string("Clip Name", "");
    let out_anim = b.out_object("Anim");
    let out_length_loop = b.out_number("Loop Length");
    let out_length = b.out_number("Length");
    b.animated(value);
    let anim: Rc<dyn Any> = Rc::new(AnimRef(value));
    let mut op = AnimOp { value, looping, clip, clip_name, out_anim, out_length_loop, out_length, anim, loop_changed: false, due: None };
    op.update(b.e); // updateUi()
    b.before_frame();
    Box::new(op)
}

impl AnimOp {
    fn update(&mut self, e: &mut Engine) {
        e.set(self.out_anim, Value::Obj(self.anim.clone()));
        if e.bool(self.clip) {
            let name = format!("_clip{}", e.get(self.clip_name).as_str());
            e.set_var_value(&name, Value::Obj(self.anim.clone()));
        }
        let (len_loop, len) = match e.anim_slot(self.value).map(|i| &e.animated[i].anim) {
            Some(a) if !a.keys().is_empty() => (a.length_loop(), a.length()),
            _ => (0.0, 0.0),
        };
        e.set_num(self.out_length_loop, len_loop);
        e.set_num(self.out_length, len);
    }

    /// animVal.anim.setLoop(loopstr.indexOf(inloop.get())); -1 (unknown name) loops like Repeat
    fn apply_loop(&self, e: &mut Engine) {
        let mode = e.get(self.looping).as_str();
        let l = LOOP_NAMES.iter().position(|n| *n == mode).map_or(Loop::Repeat, |i| Loop::from_cables(i as u32));
        if let Some(i) = e.anim_slot(self.value) {
            e.animated[i].anim = e.animated[i].anim.with_looping(l);
        }
    }
}

impl Op for AnimOp {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.value || p == self.clip {
            self.update(e);
        } else if p == self.clip_name {
            self.due = Some(e.now + 0.5);
        } else if p == self.looping {
            self.loop_changed = true;
            self.apply_loop(e);
        }
    }
    /// the patch file's anim (loaded after all port values here) comes before the loop port in
    /// cables, so a changed loop port wins
    fn values_set(&mut self, e: &mut Engine) {
        if self.loop_changed {
            self.apply_loop(e);
        }
    }
    fn before_frame(&mut self, e: &mut Engine, now: f64) {
        if self.due.is_some_and(|d| d <= now) {
            self.due = None;
            self.update(e);
        }
    }
}
