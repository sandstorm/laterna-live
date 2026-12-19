//! Easing ids (AnimKey.EASING_*) and the curves that shape the fraction between two keys.

use std::f64::consts::PI;

pub const LINEAR: u32 = 0;
pub const ABSOLUTE: u32 = 1;
pub const SMOOTHSTEP: u32 = 2;
pub const SMOOTHERSTEP: u32 = 3;
pub const CUBICSPLINE: u32 = 4;
pub const CUBIC_IN: u32 = 5;
pub const CUBIC_OUT: u32 = 6;
pub const CUBIC_INOUT: u32 = 7;
pub const EXPO_IN: u32 = 8;
pub const EXPO_OUT: u32 = 9;
pub const EXPO_INOUT: u32 = 10;
pub const SIN_IN: u32 = 11;
pub const SIN_OUT: u32 = 12;
pub const SIN_INOUT: u32 = 13;
pub const BACK_IN: u32 = 14;
pub const BACK_OUT: u32 = 15;
pub const BACK_INOUT: u32 = 16;
pub const ELASTIC_IN: u32 = 17;
pub const ELASTIC_OUT: u32 = 18;
pub const BOUNCE_IN: u32 = 19;
pub const BOUNCE_OUT: u32 = 21;
pub const QUART_IN: u32 = 22;
pub const QUART_OUT: u32 = 23;
pub const QUART_INOUT: u32 = 24;
pub const QUINT_IN: u32 = 25;
pub const QUINT_OUT: u32 = 26;
pub const QUINT_INOUT: u32 = 27;
/// a key that plays another animation ("clip", found by variable name: Key::clip_id);
/// absolute when the clip can't be found
pub const CLIP: u32 = 28;

/// The fraction `t` (0 at the first key, 1 at the next) shaped by an easing; linear and the easings
/// that do not interpolate (ABSOLUTE, CLIP, CUBICSPLINE: see Anim) leave it as it is.
pub(crate) fn shape(easing: u32, mut t: f64) -> f64 {
    match easing {
        SMOOTHSTEP => {
            let x = t.clamp(0.0, 1.0);
            t = x * x * (3.0 - 2.0 * x);
        }
        SMOOTHERSTEP => {
            let x = t.clamp(0.0, 1.0);
            t = x * x * x * (x * (x * 6.0 - 15.0) + 10.0);
        }
        CUBIC_IN => t = t * t * t,
        CUBIC_OUT => {
            t -= 1.0;
            t = t * t * t + 1.0;
        }
        CUBIC_INOUT => {
            t *= 2.0;
            if t < 1.0 {
                t = 0.5 * t * t * t;
            } else {
                t -= 2.0;
                t = 0.5 * (t * t * t + 2.0);
            }
        }
        EXPO_IN => t = 2f64.powf(10.0 * (t - 1.0)),
        EXPO_OUT => t = -(2f64.powf(-10.0 * t)) + 1.0,
        EXPO_INOUT => {
            t *= 2.0;
            if t < 1.0 {
                t = 0.5 * 2f64.powf(10.0 * (t - 1.0));
            } else {
                t -= 1.0;
                t = 0.5 * (-(2f64.powf(-10.0 * t)) + 2.0);
            }
        }
        SIN_IN => t = -(t * PI / 2.0).cos() + 1.0,
        SIN_OUT => t = (t * PI / 2.0).sin(),
        SIN_INOUT => t = -0.5 * ((PI * t).cos() - 1.0),
        BACK_IN => {
            let s = 1.70158;
            t = t * t * ((s + 1.0) * t - s);
        }
        BACK_OUT => {
            let s = 1.70158;
            t -= 1.0;
            t = t * t * ((s + 1.0) * t + s) + 1.0;
        }
        BACK_INOUT => {
            let s = 1.70158 * 1.525;
            t *= 2.0;
            if t < 1.0 {
                t = 0.5 * (t * t * ((s + 1.0) * t - s));
            } else {
                t -= 2.0;
                t = 0.5 * (t * t * ((s + 1.0) * t + s) + 2.0);
            }
        }
        ELASTIC_IN => t = elastic(t, false),
        ELASTIC_OUT => t = elastic(t, true),
        // cables uses the same (out) bounce curve for both
        BOUNCE_IN | BOUNCE_OUT => t = bounce(t),
        QUART_IN => t = t * t * t * t,
        QUART_OUT => {
            t -= 1.0;
            t = -(t * t * t * t - 1.0);
        }
        QUART_INOUT => {
            t /= 0.5;
            if t < 1.0 {
                t = 0.5 * t * t * t * t;
            } else {
                t -= 2.0;
                t = -0.5 * (t * t * t * t - 2.0);
            }
        }
        QUINT_IN => t = t * t * t * t * t,
        QUINT_OUT => {
            t -= 1.0;
            t = t * t * t * t * t + 1.0;
        }
        QUINT_INOUT => {
            t /= 0.5;
            if t < 1.0 {
                t = 0.5 * t * t * t * t * t;
            } else {
                t -= 2.0;
                t = 0.5 * (t * t * t * t * t + 2.0);
            }
        }
        _ => {}
    }
    t
}

fn bounce(mut t: f64) -> f64 {
    if t < 1.0 / 2.75 {
        7.5625 * t * t
    } else if t < 2.0 / 2.75 {
        t -= 1.5 / 2.75;
        7.5625 * t * t + 0.75
    } else if t < 2.5 / 2.75 {
        t -= 2.25 / 2.75;
        7.5625 * t * t + 0.9375
    } else {
        t -= 2.625 / 2.75;
        7.5625 * t * t + 0.984375
    }
}

fn elastic(t: f64, out: bool) -> f64 {
    if t == 0.0 {
        return 0.0;
    }
    if t == 1.0 {
        return 1.0;
    }
    let p = 0.3;
    let s = p / (2.0 * PI) * (1.0f64).asin();
    if out {
        2f64.powf(-10.0 * t) * ((t - s) * (2.0 * PI) / p).sin() + 1.0
    } else {
        let t = t - 1.0;
        -(2f64.powf(10.0 * t) * ((t - s) * (2.0 * PI) / p).sin())
    }
}
