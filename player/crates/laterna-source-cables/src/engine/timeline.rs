//! The timeline: ports animated by keyframes and the patch timer that drives them.

use std::collections::HashMap;
use super::builder::Builder;
use super::graph::Engine;
use super::value::{OpId, PortId, Value};

pub struct AnimatedPort {
    pub port: PortId,
    pub anim: laterna_algo_keyframes::Anim,
    /// value the last change event was fired for (Port.#oldAnimVal)
    pub(super) last_fired: Option<f64>,
    // --- timeline ---
    /// frame in which the port was read (port.get() caches per frameNum; see Engine::get_anim)
    pub(super) read_frame: u64,
    /// (frame, timeline time) the stored value was evaluated at
    eval: (u64, f64),
}

// --- timeline ---
impl AnimatedPort {
    pub(super) fn new(port: PortId, anim: laterna_algo_keyframes::Anim) -> AnimatedPort {
        AnimatedPort { port, anim, last_fired: None, read_frame: u64::MAX, eval: (u64::MAX, 0.0) }
    }
}

/// Timeline state beyond patch.timer.
#[derive(Default)]
pub struct TimelineState {
    /// op -> indices into Engine::animated (Op.updateAnims); rebuilt when None
    pub(super) anim_index: Option<HashMap<OpId, Vec<usize>>>,
    /// CABLES.timelineConfig.fps (Ops.TimeLine.TimelineConfig); None = no config (30 fps)
    pub fps: Option<f64>,
    /// last key time of anims on ports that are not animated (they count for patch.animMaxTime)
    pub inactive_anim_max: f64,
}

/// An Anim carried by an object port or a patch variable (Ops.TimeLine.Anim's "Anim" output):
/// the animated port whose anim it is.
pub struct AnimRef(pub PortId);

/// performance.now() readings the reference page takes before the patch constructor starts
/// its timer (11 x 0.1 µs, see docs/protocol.md); keeps key boundaries on the same side.
pub const TIMER_START_EPS: f64 = 11.0 * 1e-7 / 1000.0;

// --- timeline ---
impl<'a> Builder<'a> {
    /// port.setAnimated(true) in an op constructor: keys the port's current value at t=0; a
    /// keyframe animation in the patch file replaces the keys (Anim.deserialize with clear)
    pub fn animated(&mut self, p: PortId) {
        let anim = laterna_algo_keyframes::Anim::constant(self.e.ports[p].value.num());
        self.e.animated.push(AnimatedPort::new(p, anim));
        self.e.timeline.anim_index = None;
    }
}

// Animated ports evaluate lazily in cables (port.get(): once per frame, at the timer time of the
// first read). Engine::frame evaluates them all after the timer update; a port is evaluated again
// when its op is triggered (op.updateAnims) or the timeline is moved (`timeline_set_time`) before
// it was read in this frame, so ops that seek the timer or overwrite its time affect the rest of
// the frame like in cables.
impl Engine {
    /// stores the port's anim value at timeline time `t`
    pub(super) fn eval_anim(&mut self, i: usize, t: f64) -> f64 {
        let v = self.anim_value(i, t);
        let p = self.animated[i].port;
        self.ports[p].value = Value::Num(v);
        self.animated[i].eval = (self.frame, t);
        v
    }

    /// Anim.getValue(t) of `animated[i]`, playing clip keys (EASING_CLIP) from patch variables
    pub fn anim_value(&mut self, i: usize, t: f64) -> f64 {
        if !self.animated[i].anim.has_clips() {
            return self.animated[i].anim.value_at(t);
        }
        // taken out while it runs: a clip plays another animated port's anim
        let anim = std::mem::take(&mut self.animated[i].anim);
        let v = anim.value_at_with(t, &mut |id, perc| self.clip_value(id, perc));
        self.animated[i].anim = anim;
        v
    }

    /// key.clip = patch.getVar(key.clipId).getValue(); clip.getValue(perc * clip.getLength())
    fn clip_value(&mut self, id: &str, perc: f64) -> Option<f64> {
        let var = self.get_var(id)?;
        let port = match self.var_value(var) {
            Value::Obj(o) => o.downcast_ref::<AnimRef>()?.0,
            _ => return None,
        };
        let j = self.anim_slot(port)?;
        let len = self.animated[j].anim.length();
        Some(self.anim_value(j, perc * len))
    }

    /// index into `animated` of an animated port
    pub fn anim_slot(&self, port: PortId) -> Option<usize> {
        self.animated.iter().position(|a| a.port == port)
    }

    /// op.updateAnims(): port.updateAnim() for each animated in-port of the op, in port order
    pub fn update_op_anims(&mut self, op: OpId) {
        if self.timeline.anim_index.is_none() {
            let mut index: HashMap<OpId, Vec<usize>> = HashMap::new();
            for (i, a) in self.animated.iter().enumerate() {
                index.entry(self.ports[a.port].op).or_default().push(i);
            }
            for list in index.values_mut() {
                list.sort_by_key(|&i| {
                    let p = self.animated[i].port;
                    self.ops[self.ports[p].op].ports.iter().position(|&q| q == p)
                });
            }
            self.timeline.anim_index = Some(index);
        }
        let Some(list) = self.timeline.anim_index.as_ref().and_then(|m| m.get(&op)).cloned() else { return };
        for i in list {
            self.get_anim(i);
            // updateAnim: change event when the value differs from the one last fired
            let p = self.animated[i].port;
            let v = self.ports[p].value.num();
            if self.animated[i].last_fired != Some(v) {
                self.animated[i].last_fired = Some(v);
                self.with_op(op, |o, e| o.changed(e, p));
            }
        }
    }

    /// port.get() on an animated port: the first read in a frame evaluates at the timer time
    pub fn get_anim(&mut self, i: usize) -> f64 {
        if self.animated[i].read_frame != self.frame {
            self.animated[i].read_frame = self.frame;
            let t = self.timer.time();
            if self.animated[i].eval != (self.frame, t) {
                return self.eval_anim(i, t);
            }
        }
        self.ports[self.animated[i].port].value.num()
    }

    /// timer.setTime(t); animated ports not read yet in this frame see the new time
    pub fn timeline_set_time(&mut self, t: f64) {
        self.timer.set_time(t);
        let t = self.timer.time();
        for i in 0..self.animated.len() {
            if self.animated[i].read_frame != self.frame {
                self.eval_anim(i, t);
            }
        }
    }

    /// patch.updateAnimMaxTime(): the last key time over all port anims (at least 0)
    pub fn anim_max_time(&self) -> f64 {
        self.animated.iter().map(|a| a.anim.length()).fold(self.timeline.inactive_anim_max, f64::max).max(0.0)
    }
}
