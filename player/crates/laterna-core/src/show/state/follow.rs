//! `Follow`: what a value follows instead of staying fixed (a curve over some beats, or the sound), between two ends;
//! and its JSON (`"anims"` in state.json, `anim` in the page's messages).

use serde_json::{json, Value as Json};

#[derive(Clone, Copy, Debug, PartialEq)]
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

/// The curves by name; the first six are those `RandomCurve` picks from.
pub const CURVES: [(&str, Curve); 9] = [
    ("sine", Curve::Sine),
    ("triangle", Curve::Triangle),
    ("square", Curve::Square),
    ("up", Curve::Up),
    ("down", Curve::Down),
    ("hit", Curve::Hit),
    ("random", Curve::Random),
    ("randomCurve", Curve::RandomCurve),
    ("randomColor", Curve::RandomColor),
];

/// The sound's bands, by index.
pub const BANDS: [&str; 4] = ["bass", "mid", "high", "all"];

const EACH: [(&str, Each); 3] = [("switch", Each::Switch), ("random", Each::Random), ("randomColor", Each::RandomColor)];

/// What a value follows: a curve over some beats, the level of a band, or the hits in one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Signal {
    Beat { curve: Curve, beats: f64 },
    /// the level of the band `BANDS[k]`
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

/// What a value follows, between the two `ends`.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "Json", into = "Json")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(as = "FollowJson"))]
pub struct Follow {
    pub signal: Signal,
    pub ends: Ends,
    /// what changes in steps (random, at each hit) glides there instead of jumping
    pub soft: bool,
}

impl Follow {
    /// {"mode": "beat", "curve": "sine", "beats": 4, "from": 0, "to": 1} | {"mode": "audio", "band": "bass", …}; audio also
    /// with "each": "switch" | "random" | "randomColor" (a step at each hit, else the level); steps with "soft": true glide.
    /// The ends of a colour are [r, g, b, a] (or [r, g, b]).
    pub fn from_json(v: &Json) -> Result<Follow, String> {
        let wrong = |what: &str| format!("{} in the follow {} (mode: beat, curve, beats 0.05..256 | mode: audio, band, each; from, to; soft)", what, v);
        let num = |k: &str| v[k].as_f64().filter(|n| n.is_finite());
        let signal = match v["mode"].as_str() {
            Some("beat") => {
                let curve = CURVES.iter().find(|(n, _)| v["curve"] == *n).ok_or_else(|| wrong("no curve"))?.1;
                Signal::Beat { curve, beats: num("beats").filter(|b| (0.05..=256.0).contains(b)).ok_or_else(|| wrong("no beats"))? }
            }
            Some("audio") => {
                let band = BANDS.iter().position(|n| v["band"] == *n).ok_or_else(|| wrong("no band"))?;
                match v["each"].as_str() {
                    None | Some("level") => Signal::Level(band),
                    Some(each) => Signal::Hits { band, each: EACH.iter().find(|(n, _)| *n == each).ok_or_else(|| wrong("no such each"))?.1 },
                }
            }
            _ => return Err(wrong("no mode")),
        };
        let color = |k: &str| -> Option<[f64; 4]> {
            let c: Vec<f64> = v[k].as_array()?.iter().map(|x| x.as_f64().filter(|n| n.is_finite())).collect::<Option<_>>()?;
            (c.len() == 3 || c.len() == 4).then(|| [c[0], c[1], c[2], c.get(3).copied().unwrap_or(1.0)])
        };
        let ends = match (num("from"), num("to"), color("from"), color("to")) {
            (Some(a), Some(b), ..) => Ends::Numbers(a, b),
            (.., Some(a), Some(b)) => Ends::Colors(a, b),
            _ => return Err(wrong("no ends")),
        };
        let any_color = matches!(signal, Signal::Beat { curve: Curve::RandomColor, .. } | Signal::Hits { each: Each::RandomColor, .. });
        if any_color && matches!(ends, Ends::Numbers(..)) {
            return Err(wrong("a colour curve for a number"));
        }
        Ok(Follow { signal, ends, soft: v["soft"] == true })
    }

    /// Its JSON, as `from_json` reads it (with "soft", and "each" for the sound).
    pub fn to_json(&self) -> Json {
        let mut v = match self.signal {
            Signal::Beat { curve, beats } => {
                json!({"mode": "beat", "curve": CURVES.iter().find(|(_, c)| *c == curve).map(|(n, _)| *n), "beats": beats})
            }
            Signal::Level(band) => json!({"mode": "audio", "band": BANDS[band], "each": "level"}),
            Signal::Hits { band, each } => json!({"mode": "audio", "band": BANDS[band], "each": EACH.iter().find(|(_, e)| *e == each).map(|(n, _)| *n)}),
        };
        let (from, to) = match self.ends {
            Ends::Numbers(a, b) => (json!(a), json!(b)),
            Ends::Colors(a, b) => (json!(a), json!(b)),
        };
        v["from"] = from;
        v["to"] = to;
        v["soft"] = json!(self.soft);
        v
    }

    /// "beat" or "audio": what it follows, the beat or the sound.
    pub fn mode(&self) -> &'static str {
        match self.signal {
            Signal::Beat { .. } => "beat",
            _ => "audio",
        }
    }
}

impl TryFrom<Json> for Follow {
    type Error = String;

    fn try_from(v: Json) -> Result<Follow, String> {
        Follow::from_json(&v)
    }
}

impl From<Follow> for Json {
    fn from(f: Follow) -> Json {
        f.to_json()
    }
}

/// Follow's JSON as `to_json` writes it, for TypeScript ("each" may be left out when it is read: the level).
#[cfg(feature = "ts")]
#[derive(ts_rs::TS)]
#[ts(tag = "mode", rename_all = "lowercase")]
#[allow(dead_code)]
enum FollowJson {
    Beat { curve: Curve, beats: f64, from: EndJson, to: EndJson, soft: bool },
    Audio { band: BandJson, each: EachJson, from: EndJson, to: EndJson, soft: bool },
}

#[cfg(feature = "ts")]
#[derive(ts_rs::TS)]
#[ts(rename = "Band", rename_all = "lowercase")]
#[allow(dead_code)]
enum BandJson {
    Bass,
    Mid,
    High,
    All,
}

#[cfg(feature = "ts")]
#[derive(ts_rs::TS)]
#[ts(rename = "Each", rename_all = "camelCase")]
#[allow(dead_code)]
enum EachJson {
    Level,
    Switch,
    Random,
    RandomColor,
}

/// An end: a number, or a colour [r, g, b, a].
#[cfg(feature = "ts")]
#[derive(ts_rs::TS)]
#[ts(rename = "FollowEnd", untagged)]
#[allow(dead_code)]
enum EndJson {
    Number(f64),
    Color([f64; 4]),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_both_ways() {
        for v in [
            json!({"mode": "beat", "curve": "sine", "beats": 4.0, "from": 0.5, "to": 1.0, "soft": false}),
            json!({"mode": "audio", "band": "bass", "each": "randomColor", "from": [0.0, 0.0, 0.0, 1.0], "to": [1.0, 0.5, 0.0, 1.0], "soft": true}),
            json!({"mode": "audio", "band": "all", "each": "level", "from": 2.0, "to": 0.0, "soft": false}),
        ] {
            assert_eq!(Follow::from_json(&v).unwrap().to_json(), v);
        }
        let short = Follow::from_json(&json!({"mode": "audio", "band": "mid", "from": 0, "to": 1})).unwrap();
        assert_eq!((short.signal, short.soft, short.mode()), (Signal::Level(1), false, "audio"), "the level, not soft");
    }

    #[test]
    fn what_is_refused() {
        for (v, why) in [
            (json!(null), "no mode"),
            (json!({"mode": "beat", "curve": "nope", "beats": 1, "from": 0, "to": 1}), "no curve"),
            (json!({"mode": "beat", "curve": "sine", "beats": 0, "from": 0, "to": 1}), "no beats"),
            (json!({"mode": "audio", "band": "bass", "each": "twice", "from": 0, "to": 1}), "no such each"),
            (json!({"mode": "audio", "band": "bass", "from": 0}), "no ends"),
            (json!({"mode": "beat", "curve": "randomColor", "beats": 1, "from": 0, "to": 1}), "a colour curve for a number"),
        ] {
            let e = Follow::from_json(&v).unwrap_err();
            assert!(e.starts_with(why), "{}: {}", why, e);
        }
    }
}
