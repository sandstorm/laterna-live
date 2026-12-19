//! One keyframe (cables' AnimKey) and the bezier between two of them.

use crate::easing;

#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    pub time: f64,
    pub value: f64,
    pub easing: u32,
    pub cp1: Option<[f64; 2]>,
    pub cp2: Option<[f64; 2]>,
    /// AnimKey.clipId: the patch variable holding the Anim an EASING_CLIP key plays
    pub clip_id: Option<String>,
}

impl Key {
    pub fn new(time: f64, value: f64, easing: u32) -> Key {
        Key { time, value, easing: known_easing(easing), cp1: None, cp2: None, clip_id: None }
    }
}

/// AnimKey.setEasing falls back to linear for unknown ids
fn known_easing(e: u32) -> u32 {
    if e <= 19 || (21..=28).contains(&e) { e } else { easing::LINEAR }
}

/// AnimKey.cubicSpline: point on the bezier between two keys (defaults fill missing handles)
pub(crate) fn cubic_spline(t: f64, k1: &Key, k2: &Key) -> [f64; 2] {
    let ti = 1.0 - t;
    let (c0, c1, c2, c3) = (ti * ti * ti, 3.0 * ti * ti * t, 3.0 * ti * t * t, t * t * t);
    let k1cp2 = k1.cp2.unwrap_or([0.5, 0.0]);
    let k2cp1 = k2.cp1.unwrap_or([-0.5, 0.0]);
    let x1 = (k1cp2[0] + k1.time).min(k2.time);
    let xp = (k2cp1[0] + k2.time).max(k1.time);
    let x = c0 * k1.time + c1 * x1 + c2 * xp + c3 * k2.time;
    let y = c0 * k1.value + c1 * (k1cp2[1] + k1.value) + c2 * (k2cp1[1] + k2.value) + c3 * k2.value;
    [x, y]
}
