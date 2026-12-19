//! A colour on one fader: black at the bottom end, the hue from there up, white at the top end. How strong and bright the colour is stays; one
//! that is nearly grey or black gets enough of both to show a hue.

use serde_json::{json, Value};

/// below this the colour fades to black
const DARK: f64 = 0.1;
/// from DARK up to here the hue goes once around, above it the colour fades to white
const HUES: f64 = 0.9;

/// A colour as a fader set it: while it is still that, the fader is where it was, and the way back from white or black leads to the
/// colour it came from.
#[derive(Clone, Copy, Debug)]
pub struct Set {
    color: [f64; 4],
    pos: f64,
    strong: f64,
    bright: f64,
}

pub fn color_of(v: &Value) -> Option<[f64; 4]> {
    let a = v.as_array().filter(|a| a.len() >= 3)?;
    let c = |k: usize| a.get(k).and_then(|x| x.as_f64());
    Some([c(0)?, c(1)?, c(2)?, c(3).unwrap_or(1.0)])
}

fn same(a: [f64; 4], b: [f64; 4]) -> bool {
    (0..3).all(|k| (a[k] - b[k]).abs() < 1e-6)
}

/// Where the fader of the colour `now` is (0..1).
pub fn pos(now: [f64; 4], set: Option<&Set>) -> f64 {
    if let Some(s) = set.filter(|s| same(s.color, now)) {
        return s.pos;
    }
    let (hue, strong, bright) = hsv(now);
    if bright < 0.02 {
        0.0
    } else if strong < 0.02 && bright > 0.98 {
        1.0
    } else {
        DARK + hue * (HUES - DARK)
    }
}

/// The colour `now` with its fader moved to `pos`.
pub fn moved(now: [f64; 4], set: Option<&Set>, pos: f64) -> Set {
    let (strong, bright) = match set.filter(|s| same(s.color, now)) {
        Some(s) => (s.strong, s.bright),
        None => {
            let (_, s, b) = hsv(now);
            (if s < 0.25 { 0.8 } else { s }, if b < 0.15 { 0.8 } else { b })
        }
    };
    let pos = pos.clamp(0.0, 1.0);
    let white = ((pos - HUES) / (1.0 - HUES)).max(0.0);
    let light = (pos / DARK).min(1.0);
    let hue = ((pos - DARK) / (HUES - DARK)).clamp(0.0, 1.0);
    let [r, g, b] = rgb(hue, strong * (1.0 - white), (bright + (1.0 - bright) * white) * light);
    Set { color: [r, g, b, now[3]], pos, strong, bright }
}

impl Set {
    pub fn value(&self) -> Value {
        json!(self.color)
    }
}

/// hue, saturation, value: 0..1 each
fn hsv(c: [f64; 4]) -> (f64, f64, f64) {
    let [r, g, b] = [c[0], c[1], c[2]].map(|x| x.clamp(0.0, 1.0));
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    if d < 1e-9 {
        return (0.0, 0.0, max);
    }
    let h = if max == r { ((g - b) / d).rem_euclid(6.0) } else if max == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    (h / 6.0, d / max, max)
}

fn rgb(h: f64, s: f64, v: f64) -> [f64; 3] {
    [5.0, 3.0, 1.0].map(|n| {
        let k = (n + h * 6.0) % 6.0;
        v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: [f64; 4], b: [f64; 4]) -> bool {
        (0..4).all(|k| (a[k] - b[k]).abs() < 1e-9)
    }

    #[test]
    fn around_to_white_and_to_black() {
        let at = |hue: f64| DARK + hue * (HUES - DARK);
        let red = [1.0, 0.0, 0.0, 0.5];
        assert_eq!(pos(red, None), DARK);
        assert!(near(moved(red, None, at(1.0 / 3.0)).color, [0.0, 1.0, 0.0, 0.5]), "green, as opaque as before");
        assert!(near(moved(red, None, at(2.0 / 3.0)).color, [0.0, 0.0, 1.0, 0.5]));
        // a fader that is where the colour says does not change it
        let navy = [0.16, 0.14, 0.31, 1.0];
        assert!(near(moved(navy, None, pos(navy, None)).color, navy));
        // to white and back: the dark navy again, and the fader stays where it was put
        let white = moved(navy, None, 1.0);
        assert!(near(white.color, [1.0; 4]));
        assert_eq!(pos(white.color, None), 1.0, "any white");
        let half = moved(white.color, Some(&white), 0.95);
        assert_eq!(pos(half.color, Some(&half)), 0.95);
        assert!(near(moved(half.color, Some(&half), pos(navy, None)).color, navy));
        // to black and back likewise
        let black = moved(navy, None, 0.0);
        assert!(near(black.color, [0.0, 0.0, 0.0, 1.0]));
        assert_eq!(pos(black.color, None), 0.0, "any black");
        assert!(near(moved(black.color, Some(&black), pos(navy, None)).color, navy));
        assert!(near(moved(red, None, DARK / 2.0).color, [0.5, 0.0, 0.0, 0.5]), "dark red on the way");
        // changed from elsewhere: what was set is over
        assert_eq!(pos(red, Some(&half)), DARK);
    }

    #[test]
    fn grey_and_black_get_a_hue() {
        for c in [[0.5, 0.5, 0.5, 1.0], [0.0, 0.0, 0.0, 1.0], [1.0; 4]] {
            let (_, s, v) = hsv(moved(c, None, 0.3).color);
            assert!(s > 0.7 && v > 0.4, "{:?}", c);
        }
    }
}
