//! Ops.Math.MaxSinceReset_v2 / MinSinceReset_v2.

use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::js::{js_max, js_min};

/// MaxSinceReset_v2 / MinSinceReset_v2
fn since_reset(b: &mut Builder, out: &'static str, max: bool) -> Box<dyn Op> {
    let (mut first, mut last) = (true, 0.0);
    func(b, &[F("Value", 0.0), T("Reset"), ON(out, 0.0)], true, move |c, ev| {
        let reset = matches!(ev, Ev::Init | Ev::Trigger(1) | Ev::Link(0));
        if reset {
            first = true;
        }
        if reset || ev.changed(&[0]) {
            let v = c.n(0);
            last = if first { v } else if max { js_max(last, v) } else { js_min(last, v) };
            c.set(2, last);
            first = false;
        }
    })
}

pub fn max_since_reset_v2(b: &mut Builder) -> Box<dyn Op> {
    since_reset(b, "Maximum", true)
}

pub fn min_since_reset_v2(b: &mut Builder) -> Box<dyn Op> {
    since_reset(b, "Minimum", false)
}
