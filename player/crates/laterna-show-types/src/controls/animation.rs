//! `Animation`: what moves a value instead of it staying fixed (a curve over some beats, or the sound), between two
//! ends; and its JSON (`AnimationJson`: in state.json's "animations", in the page's messages).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
pub enum Curve {
    Sine,
    Triangle,
    Square,
    Up,
    Down,
    /// up within the attack, down with the release
    Hit,
    /// another value each time
    Random,
    /// another colour each time, whatever the two ends are (only for colours)
    RandomColor,
    /// another curve each time
    RandomCurve,
}

/// The curves `RandomCurve` picks from.
pub const PICKED_CURVES: [Curve; 6] = [Curve::Sine, Curve::Triangle, Curve::Square, Curve::Up, Curve::Down, Curve::Hit];

/// The sound's bands; a band is its index here.
const BANDS: [Band; 4] = [Band::Bass, Band::Mid, Band::High, Band::All];

/// What a value follows: a curve over some beats, the level of a band, or the hits in one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Signal {
    Beat { curve: Curve, beats: f64 },
    /// the level of band k (bass, mid, high, all)
    Level(usize),
    /// another step at each hit in a band: the other end, a random value or colour
    Hits { band: usize, each: Each },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Each {
    Switch,
    Random,
    RandomColor,
}

/// The two ends: numbers, or colours [r, g, b, a].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ends {
    Numbers(f64, f64),
    Colors([f64; 4], [f64; 4]),
}

/// What moves a value, between the two `ends`. As JSON: `AnimationJson`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "AnimationJson", into = "AnimationJson")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(as = "AnimationJson"))]
pub struct Animation {
    pub signal: Signal,
    pub ends: Ends,
    /// what changes in steps (random, at each hit) glides there instead of jumping
    pub soft: bool,
}

impl Animation {
    /// "beat" or "audio": what moves it, the beat or the sound.
    pub fn mode(&self) -> &'static str {
        match self.signal {
            Signal::Beat { .. } => "beat",
            _ => "audio",
        }
    }
}

/// An animation's JSON: {"mode": "beat", "curve": "sine", "beats": 4, "from": 0, "to": 1} | {"mode": "audio", "band":
/// "bass", "each": "level", …}; "each" (the level if left out) and "soft" (false) may be left out. The ends of a
/// colour are [r, g, b, a] (or [r, g, b]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(tag = "mode", rename_all = "lowercase"))]
pub enum AnimationJson {
    Beat {
        curve: Curve,
        beats: f64,
        from: End,
        to: End,
        #[serde(default)]
        soft: bool,
    },
    Audio {
        band: Band,
        #[serde(default)]
        each: EachJson,
        from: End,
        to: End,
        #[serde(default)]
        soft: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "lowercase"))]
pub enum Band {
    Bass,
    Mid,
    High,
    All,
}

/// What the sound does to the value: moves it with the band's level, or a step at each hit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename = "Each", rename_all = "camelCase"))]
pub enum EachJson {
    #[default]
    Level,
    Switch,
    Random,
    RandomColor,
}

/// An end: a number, or a colour [r, g, b, a] (read also as [r, g, b]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename = "AnimationEnd", untagged))]
pub enum End {
    Number(f64),
    Color(#[cfg_attr(feature = "ts", ts(as = "[f64; 4]"))] Vec<f64>),
}

impl TryFrom<AnimationJson> for Animation {
    type Error = String;

    fn try_from(json: AnimationJson) -> Result<Animation, String> {
        let wrong = |what: &str| format!("{} in the animation {:?} (beats 0.05..256; from, to: numbers or colours)", what, json);
        let (signal, from, to, soft) = match &json {
            AnimationJson::Beat { curve, beats, from, to, soft } => {
                if !(beats.is_finite() && (0.05..=256.0).contains(beats)) {
                    return Err(wrong("no beats"));
                }
                (Signal::Beat { curve: *curve, beats: *beats }, from, to, *soft)
            }
            AnimationJson::Audio { band, each, from, to, soft } => {
                let band = BANDS.iter().position(|b| b == band).unwrap_or(0);
                let signal = match each {
                    EachJson::Level => Signal::Level(band),
                    EachJson::Switch => Signal::Hits { band, each: Each::Switch },
                    EachJson::Random => Signal::Hits { band, each: Each::Random },
                    EachJson::RandomColor => Signal::Hits { band, each: Each::RandomColor },
                };
                (signal, from, to, *soft)
            }
        };
        let ends = match (from, to) {
            (End::Number(from), End::Number(to)) if from.is_finite() && to.is_finite() => Ends::Numbers(*from, *to),
            (End::Color(from), End::Color(to)) => Ends::Colors(colour(from).ok_or_else(|| wrong("no ends"))?, colour(to).ok_or_else(|| wrong("no ends"))?),
            _ => return Err(wrong("no ends")),
        };
        let colour_only = matches!(signal, Signal::Beat { curve: Curve::RandomColor, .. } | Signal::Hits { each: Each::RandomColor, .. });
        if colour_only && matches!(ends, Ends::Numbers(..)) {
            return Err(wrong("a colour curve for a number"));
        }
        Ok(Animation { signal, ends, soft })
    }
}

/// [r, g, b, a] or [r, g, b] (alpha 1).
fn colour(parts: &[f64]) -> Option<[f64; 4]> {
    let fits = (parts.len() == 3 || parts.len() == 4) && parts.iter().all(|p| p.is_finite());
    fits.then(|| [parts[0], parts[1], parts[2], parts.get(3).copied().unwrap_or(1.0)])
}

impl From<Animation> for AnimationJson {
    fn from(animation: Animation) -> AnimationJson {
        let (from, to) = match animation.ends {
            Ends::Numbers(from, to) => (End::Number(from), End::Number(to)),
            Ends::Colors(from, to) => (End::Color(from.to_vec()), End::Color(to.to_vec())),
        };
        let soft = animation.soft;
        match animation.signal {
            Signal::Beat { curve, beats } => AnimationJson::Beat { curve, beats, from, to, soft },
            Signal::Level(band) => AnimationJson::Audio { band: BANDS[band], each: EachJson::Level, from, to, soft },
            Signal::Hits { band, each } => {
                let each = match each {
                    Each::Switch => EachJson::Switch,
                    Each::Random => EachJson::Random,
                    Each::RandomColor => EachJson::RandomColor,
                };
                AnimationJson::Audio { band: BANDS[band], each, from, to, soft }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn read(v: Value) -> Result<Animation, String> {
        serde_json::from_value(v).map_err(|e| e.to_string())
    }

    #[test]
    fn json_both_ways() {
        for v in [
            json!({"mode": "beat", "curve": "sine", "beats": 4.0, "from": 0.5, "to": 1.0, "soft": false}),
            json!({"mode": "audio", "band": "bass", "each": "randomColor", "from": [0.0, 0.0, 0.0, 1.0], "to": [1.0, 0.5, 0.0, 1.0], "soft": true}),
            json!({"mode": "audio", "band": "all", "each": "level", "from": 2.0, "to": 0.0, "soft": false}),
        ] {
            assert_eq!(serde_json::to_value(read(v.clone()).unwrap()).unwrap(), v);
        }
        let short = read(json!({"mode": "audio", "band": "mid", "from": 0, "to": 1})).unwrap();
        assert_eq!((short.signal, short.soft, short.mode()), (Signal::Level(1), false, "audio"), "the level, not soft");
        assert_eq!(read(json!({"mode": "beat", "curve": "up", "beats": 1, "from": [1, 0, 0], "to": [0, 0, 1]})).unwrap().ends, Ends::Colors([1.0, 0.0, 0.0, 1.0], [0.0, 0.0, 1.0, 1.0]), "alpha 1");
    }

    #[test]
    fn what_is_refused() {
        for (v, why) in [
            (json!(null), "invalid type"),
            (json!({"mode": "beat", "curve": "nope", "beats": 1, "from": 0, "to": 1}), "unknown variant `nope`"),
            (json!({"mode": "beat", "curve": "sine", "beats": 0, "from": 0, "to": 1}), "no beats"),
            (json!({"mode": "audio", "band": "bass", "each": "twice", "from": 0, "to": 1}), "unknown variant `twice`"),
            (json!({"mode": "audio", "band": "bass", "from": 0}), "missing field `to`"),
            (json!({"mode": "audio", "band": "bass", "from": 0, "to": [1, 1]}), "no ends"),
            (json!({"mode": "beat", "curve": "randomColor", "beats": 1, "from": 0, "to": 1}), "a colour curve for a number"),
        ] {
            let e = read(v).unwrap_err();
            assert!(e.contains(why), "{}: {}", why, e);
        }
    }
}
