//! Ops.Anim.*: value animators driven by triggers or the frame loop.
//!
//! Time sources, as in the JavaScript ops:
//!  - `CABLES.now()` / `performance.now()` are the patch clock, `e.now` (seconds here, ms in JS)
//!  - `patch.freeTimer` started with the patch and is updated at the start of every frame
//!  - `onAnimFrame(time)` receives the timeline time
//! Bool inputs are number ports here: `op.inBool` stores 1/0, and Port.set compares with `!==`.

mod anim_number;
mod bool_anim;
mod cables_anim;
mod lfo;
mod random_anim;
mod simple_anim;
mod sine_anim;
mod smooth;
mod timer;

pub(crate) use cables_anim::{easing_from_string, set_key};

use crate::ops::Registry;
use anim_number::anim_number;
use bool_anim::bool_anim;
use lfo::{lfo, lfo_v3, lfo_v4};
use random_anim::{random_anim, random_anim_v2};
use simple_anim::{simple_anim, simple_anim_v2};
use sine_anim::sine_anim;
use smooth::smooth;
use timer::timer_v2;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Anim.AnimNumber", anim_number);
    r.insert("Ops.Anim.BoolAnim", bool_anim);
    r.insert("Ops.Anim.LFO_v3", lfo_v3);
    r.insert("Ops.Anim.LFO_v4", lfo_v4);
    r.insert("Ops.Anim.LFO", lfo);
    r.insert("Ops.Anim.RandomAnim_v2", random_anim_v2);
    r.insert("Ops.Anim.RandomAnim", random_anim);
    r.insert("Ops.Anim.SimpleAnim_v2", simple_anim_v2);
    r.insert("Ops.Anim.SimpleAnim", simple_anim);
    r.insert("Ops.Anim.SineAnim", sine_anim);
    r.insert("Ops.Anim.Smooth", smooth);
    r.insert("Ops.Anim.Timer_v2", timer_v2);
}
