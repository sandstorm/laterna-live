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
}

impl Ease {
    /// How far the value is on its way, 0..1, after the part `x` (0..1) of the time.
    fn progress(self, x: f64) -> f64 {
        match self {
            Ease::Soft => x * x * (3.0 - 2.0 * x),
            Ease::Line => x,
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
        Some(between(&from.value, &to.value, from.ease.progress((at - from.at) / (to.at - from.at))))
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

    #[test]
    fn cleaned_by_time() {
        let float = ParamValue::Float;
        let k = Keyframes(vec![keyframe(2.0, float(1.0), Ease::Line), keyframe(f64::NAN, float(5.0), Ease::Line), keyframe(1.0, float(2.0), Ease::Line), keyframe(2.0, float(3.0), Ease::Line)]);
        assert_eq!(k.cleaned().0.iter().map(|k| (k.at, k.value.as_f64().unwrap())).collect::<Vec<_>>(), [(1.0, 2.0), (2.0, 3.0)]);
    }
}
