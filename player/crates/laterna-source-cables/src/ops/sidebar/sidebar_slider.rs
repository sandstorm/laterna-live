use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.Sidebar.Slider (v1): Result follows Input (clamped to Min..Max) and Default; on load it is Default.
/// No sidebar UI (no pointer input in renders).
pub fn sidebar_slider_v1(b: &mut Builder) -> Box<dyn Op> {
    let ports = [
        O("link"), S("Text", "Slider"), F("Min", 0.0), F("Max", 1.0), F("Step", 0.00001), B("Grey Out", false), B("Visible", true),
        F("Input", 0.5), T("Set Default"), T("Reset"), F("Default", 0.5), OO("childs"), ON("Result", 0.5),
    ];
    func(b, &ports, false, |c, ev| {
        match ev {
            Ev::Change(7) => {
                let (lo, hi) = (c.n(2), c.n(3));
                let mut v = c.n(7);
                if v > hi {
                    v = hi;
                } else if v < lo {
                    v = lo;
                }
                c.set(12, v);
            }
            Ev::Change(10) => {
                let d = c.n(10);
                c.set(12, d);
            }
            Ev::Loaded | Ev::Trigger(9) => {
                let d = c.n(10);
                c.set(12, d);
                c.set(7, d);
            }
            Ev::Trigger(8) => {
                // Set Default: the input becomes the default
                let (lo, hi) = (c.n(2), c.n(3));
                let v = c.n(7).clamp(lo.min(hi), hi.max(lo));
                c.set(12, v);
                c.set(10, v);
            }
            _ => {}
        }
    })
}
