//! `Keyframes`: one value's keyframes in a clip, and the value between them.

use laterna_source::ParamValue;
use serde::{Deserialize, Serialize};

/// How a value goes from a keyframe to the next one.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
pub enum Ease {
    /// slowly off and slowly there
    #[default]
    Soft,
    Line,
    /// stays, then jumps
    Hold,
    /// on a smooth curve through the keyframes before and after (a Catmull-Rom spline in time): no corner at a keyframe, at
    /// rest at the first and the last; a camera path's keyframes have it
    Smooth,
}

impl Ease {
    /// How far the value is on its way, 0..1, after the part `x` (0..1) of the time (`Smooth` is not on a way of its own: `smooth`).
    fn progress(self, x: f64) -> f64 {
        match self {
            Ease::Soft => x * x * (3.0 - 2.0 * x),
            Ease::Line | Ease::Smooth => x,
            Ease::Hold => 0.0,
        }
    }
}

/// A value at a moment of the clip.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Keyframe {
    /// seconds after the clip's start; one outside the clip (it was trimmed) still counts for the way to it
    pub at: f64,
    pub value: ParamValue,
    #[serde(default)]
    pub ease: Ease,
}

/// One value's keyframes, by time.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Keyframes(pub Vec<Keyframe>);

impl Keyframes {
    /// The value `at` seconds after the clip's start: the first one's before it, the last one's after it (None: there
    /// are no keyframes). `steps`: a value with nothing in between (a choice among a few numbers) only jumps.
    pub fn value(&self, at: f64, steps: bool) -> Option<ParamValue> {
        let next = self.0.iter().position(|keyframe| keyframe.at > at).unwrap_or(self.0.len());
        let Some(from) = next.checked_sub(1).map(|i| &self.0[i]) else { return self.0.first().map(|first| first.value.clone()) };
        let Some(to) = self.0.get(next).filter(|_| !steps) else { return Some(from.value.clone()) };
        if from.ease == Ease::Smooth {
            if let Some(value) = self.smooth(next - 1, at) {
                return Some(value);
            }
        }
        Some(between(&from.value, &to.value, from.ease.progress((at - from.at) / (to.at - from.at))))
    }

    /// The value at `at` between keyframe `k` and the next on the cubic Hermite curve whose slope at each keyframe is that from the one
    /// before to the one after (0 at the first and the last): it passes through every keyframe, its slope has no jump there. None:
    /// the values are not numbers of one kind.
    fn smooth(&self, k: usize, at: f64) -> Option<ParamValue> {
        let keys = &self.0;
        let (t0, t1) = (keys[k].at, keys[k + 1].at);
        let h = t1 - t0;
        let x = (at - t0) / h;
        let (x2, x3) = (x * x, x * x * x);
        let (h00, h10, h01, h11) = (2.0 * x3 - 3.0 * x2 + 1.0, x3 - 2.0 * x2 + x, -2.0 * x3 + 3.0 * x2, x3 - x2);
        // the weights of the keyframes k-1 .. k+2 (k + i - 1 at index i)
        let mut weights = [0.0, h00, h01, 0.0];
        for (end, factor) in [(k, h10 * h), (k + 1, h11 * h)] {
            if end > 0 && end + 1 < keys.len() {
                let span = keys[end + 1].at - keys[end - 1].at;
                weights[end + 2 - k] += factor / span;
                weights[end - k] -= factor / span;
            }
        }
        let terms: Vec<(&ParamValue, f64)> = (0..4).filter(|&i| weights[i] != 0.0).map(|i| (&keys[k + i - 1].value, weights[i])).collect();
        weighted_sum(&terms)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// By time, one per moment.
    pub(super) fn in_order(&self) -> bool {
        self.0.iter().all(|keyframe| keyframe.at.is_finite()) && self.0.windows(2).all(|pair| pair[0].at < pair[1].at)
    }

    /// Only what makes sense: by time, one per moment (the later one in the list).
    pub(super) fn cleaned(mut self) -> Keyframes {
        self.0.retain(|keyframe| keyframe.at.is_finite());
        self.0.sort_by(|a, b| a.at.total_cmp(&b.at));
        self.0.dedup_by(|later, kept| {
            let same = later.at == kept.at;
            if same {
                std::mem::swap(later, kept);
            }
            same
        });
        self
    }
}

/// `value * weight` added up, of numbers of one kind (None: they are not).
fn weighted_sum(terms: &[(&ParamValue, f64)]) -> Option<ParamValue> {
    let (first, _) = terms.first()?;
    let mut sum: Vec<f64> = match first {
        ParamValue::Float(_) => vec![0.0],
        ParamValue::Color(_) => vec![0.0; 4],
        ParamValue::Point(_) => vec![0.0; 2],
        _ => return None,
    };
    for (value, weight) in terms {
        let parts: &[f64] = match (value, sum.len()) {
            (ParamValue::Float(v), 1) => std::slice::from_ref(v),
            (ParamValue::Color(v), 4) => v,
            (ParamValue::Point(v), 2) => v,
            _ => return None,
        };
        sum.iter_mut().zip(parts).for_each(|(s, v)| *s += v * weight);
    }
    Some(match sum.len() {
        1 => ParamValue::Float(sum[0]),
        4 => ParamValue::Color([sum[0], sum[1], sum[2], sum[3]]),
        _ => ParamValue::Point([sum[0], sum[1]]),
    })
}

/// The part `x` (0..1) of the way from `a` to `b`; what is no number (a text, on or off) stays at `a`.
fn between(a: &ParamValue, b: &ParamValue, x: f64) -> ParamValue {
    let mix = |a: f64, b: f64| a + (b - a) * x;
    match (a, b) {
        (ParamValue::Float(a), ParamValue::Float(b)) => ParamValue::Float(mix(*a, *b)),
        (ParamValue::Color(a), ParamValue::Color(b)) => ParamValue::Color(std::array::from_fn(|i| mix(a[i], b[i]))),
        (ParamValue::Point(a), ParamValue::Point(b)) => ParamValue::Point(std::array::from_fn(|i| mix(a[i], b[i]))),
        _ => a.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keyframe(at: f64, value: ParamValue, ease: Ease) -> Keyframe {
        Keyframe { at, value, ease }
    }

    #[test]
    fn between_two() {
        let float = ParamValue::Float;
        let k = Keyframes(vec![keyframe(1.0, float(0.0), Ease::Line), keyframe(3.0, float(1.0), Ease::Soft), keyframe(5.0, float(0.0), Ease::Hold), keyframe(6.0, float(9.0), Ease::Soft)]);
        let at = |t: f64| k.value(t, false).unwrap().as_f64().unwrap();
        assert_eq!([at(0.0), at(1.0), at(1.5), at(3.0), at(4.0), at(5.9), at(6.0), at(99.0)], [0.0, 0.0, 0.25, 1.0, 0.5, 0.0, 9.0, 9.0]);
        assert!(at(3.2) > 0.96, "soft: slowly off");
        assert_eq!(k.value(2.9, true), Some(float(0.0)), "a choice jumps");
        assert_eq!(Keyframes::default().value(1.0, false), None);
    }

    #[test]
    fn colours_mix_and_texts_do_not() {
        let k = |a, b| Keyframes(vec![keyframe(0.0, a, Ease::Line), keyframe(2.0, b, Ease::Line)]).value(1.0, false).unwrap();
        assert_eq!(k(ParamValue::Color([0.0, 1.0, 0.0, 1.0]), ParamValue::Color([1.0, 0.0, 0.0, 1.0])), ParamValue::Color([0.5, 0.5, 0.0, 1.0]));
        assert_eq!(k(ParamValue::Text("a".into()), ParamValue::Text("b".into())), ParamValue::Text("a".into()));
        assert_eq!(k(ParamValue::Float(1.0), ParamValue::Bool(true)), ParamValue::Float(1.0), "of two kinds: no mix");
    }

    fn smooth_keys(keys: &[(f64, f64)]) -> Keyframes {
        Keyframes(keys.iter().map(|&(at, v)| keyframe(at, ParamValue::Float(v), Ease::Smooth)).collect())
    }

    #[test]
    fn smooth_passes_through_every_keyframe() {
        let k = smooth_keys(&[(0.0, 1.0), (1.0, 3.0), (2.5, -2.0), (4.0, 0.5)]);
        for key in &k.0 {
            assert!((k.value(key.at, false).unwrap().as_f64().unwrap() - key.value.as_f64().unwrap()).abs() < 1e-12);
        }
        let mid = k.value(0.5, false).unwrap().as_f64().unwrap();
        assert!(mid > 1.0 && mid < 3.5, "{mid}");
    }

    #[test]
    fn smooth_has_no_corner_at_a_keyframe() {
        let k = smooth_keys(&[(0.0, 0.0), (1.0, 2.0), (3.0, 1.0), (3.5, 4.0)]);
        let at = |t: f64| k.value(t, false).unwrap().as_f64().unwrap();
        let e = 1e-5;
        for t in [1.0, 3.0] {
            let (before, after) = ((at(t) - at(t - e)) / e, (at(t + e) - at(t)) / e);
            assert!((before - after).abs() < 1e-3, "at {t}: {before} vs {after}");
        }
        // the slope at the inner keyframe 1.0: from the one before to the one after
        assert!(((at(1.0 + e) - at(1.0 - e)) / (2.0 * e) - (1.0 - 0.0) / (3.0 - 0.0)).abs() < 1e-3);
        assert!((at(2.0) - 1.3833333333).abs() < 1e-9, "the same numbers as the page (keyframes.ts)");
        // at rest at both ends
        assert!(((at(e) - at(0.0)) / e).abs() < 1e-3 && ((at(3.5) - at(3.5 - e)) / e).abs() < 1e-3);
    }

    #[test]
    fn smooth_holds_with_one_keyframe_and_mixes_colours() {
        let one = smooth_keys(&[(2.0, 5.0)]);
        assert_eq!([one.value(0.0, false), one.value(9.0, false)], [Some(ParamValue::Float(5.0)), Some(ParamValue::Float(5.0))]);
        let two = Keyframes(vec![keyframe(0.0, ParamValue::Point([0.0, 2.0]), Ease::Smooth), keyframe(2.0, ParamValue::Point([2.0, 0.0]), Ease::Smooth)]);
        assert_eq!(two.value(1.0, false), Some(ParamValue::Point([1.0, 1.0])), "two: the same as soft");
        let texts = Keyframes(vec![keyframe(0.0, ParamValue::Text("a".into()), Ease::Smooth), keyframe(2.0, ParamValue::Text("b".into()), Ease::Smooth)]);
        assert_eq!(texts.value(1.0, false), Some(ParamValue::Text("a".into())));
    }

    #[test]
    fn cleaned_by_time() {
        let float = ParamValue::Float;
        let k = Keyframes(vec![keyframe(2.0, float(1.0), Ease::Line), keyframe(f64::NAN, float(5.0), Ease::Line), keyframe(1.0, float(2.0), Ease::Line), keyframe(2.0, float(3.0), Ease::Line)]);
        assert_eq!(k.cleaned().0.iter().map(|k| (k.at, k.value.as_f64().unwrap())).collect::<Vec<_>>(), [(1.0, 2.0), (2.0, 3.0)]);
    }
}
