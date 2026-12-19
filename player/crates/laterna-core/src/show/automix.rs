//! Automix as it is set: how long between two takes (`Gap`, in `TakeLength`s) and how it takes (`Take`). The ME
//! that runs itself is laterna-switcher's; this is what the command line, the commands, the snapshot and the pages
//! carry. JSON: `{"gap": {"every": 8}, "take": "auto"}`, `{"gap": {"random": {"min": 2, "max": 16}}, "take": "random"}`.

use std::num::NonZeroU8;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// Beats between two takes: one, two, or whole bars of four. As JSON and on the command line its beat count (1, 2,
/// 4, 8, 12, …); any other count is refused.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(as = "u16"))]
pub enum TakeLength {
    Beat,
    TwoBeats,
    Bars(NonZeroU8),
}

impl TakeLength {
    pub fn beats(self) -> u16 {
        match self {
            TakeLength::Beat => 1,
            TakeLength::TwoBeats => 2,
            TakeLength::Bars(bars) => bars.get() as u16 * 4,
        }
    }

    /// Every length from `min` to `max`, shortest first.
    pub fn between(min: TakeLength, max: TakeLength) -> Vec<TakeLength> {
        (min.beats()..=max.beats()).filter_map(|beats| TakeLength::try_from(beats).ok()).collect()
    }
}

impl TryFrom<u16> for TakeLength {
    type Error = String;

    fn try_from(beats: u16) -> Result<TakeLength, String> {
        match beats {
            1 => Ok(TakeLength::Beat),
            2 => Ok(TakeLength::TwoBeats),
            n if n % 4 == 0 => NonZeroU8::new(u8::try_from(n / 4).map_err(|_| format!("{} beats: at most {}", n, 255 * 4))?)
                .map(TakeLength::Bars)
                .ok_or_else(|| "0 beats: at least 1".to_string()),
            n => Err(format!("{} beats: 1, 2 or a multiple of 4", n)),
        }
    }
}

impl From<TakeLength> for u16 {
    fn from(length: TakeLength) -> u16 {
        length.beats()
    }
}

impl FromStr for TakeLength {
    type Err = String;

    fn from_str(s: &str) -> Result<TakeLength, String> {
        TakeLength::try_from(s.trim().parse::<u16>().map_err(|_| format!("{}: a number of beats", s))?)
    }
}

/// How long until the next take: always the same, or drawn anew for each take, evenly among the lengths from `min`
/// to `max`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(try_from = "GapJson", into = "GapJson")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(as = "GapJson"))]
pub enum Gap {
    Every(TakeLength),
    Random { min: TakeLength, max: TakeLength },
}

impl Gap {
    /// A random gap; `min` longer than `max` is refused.
    pub fn random(min: TakeLength, max: TakeLength) -> Result<Gap, String> {
        match min <= max {
            true => Ok(Gap::Random { min, max }),
            false => Err(format!("{} to {} beats: the shorter first", min.beats(), max.beats())),
        }
    }

    /// The lengths it chooses from.
    pub fn lengths(self) -> Vec<TakeLength> {
        match self {
            Gap::Every(length) => vec![length],
            Gap::Random { min, max } => TakeLength::between(min, max),
        }
    }

    /// The length for the next take; `chance` 0..1 picks one of a random gap's lengths.
    pub fn length(self, chance: f64) -> TakeLength {
        let lengths = self.lengths();
        lengths[((chance * lengths.len() as f64) as usize).min(lengths.len() - 1)]
    }
}

/// The command line's "8" (every 8 beats) or "2-16" (random, 2 to 16 beats).
impl FromStr for Gap {
    type Err = String;

    fn from_str(s: &str) -> Result<Gap, String> {
        match s.split_once('-') {
            Some((min, max)) => Gap::random(min.parse()?, max.parse()?),
            None => Ok(Gap::Every(s.parse()?)),
        }
    }
}

/// `Gap`'s JSON: `{"every": 8}` or `{"random": {"min": 2, "max": 16}}`.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "lowercase"))]
pub enum GapJson {
    Every(TakeLength),
    Random { min: TakeLength, max: TakeLength },
}

impl TryFrom<GapJson> for Gap {
    type Error = String;

    fn try_from(json: GapJson) -> Result<Gap, String> {
        match json {
            GapJson::Every(length) => Ok(Gap::Every(length)),
            GapJson::Random { min, max } => Gap::random(min, max),
        }
    }
}

impl From<Gap> for GapJson {
    fn from(gap: Gap) -> GapJson {
        match gap {
            Gap::Every(length) => GapJson::Every(length),
            Gap::Random { min, max } => GapJson::Random { min, max },
        }
    }
}

/// How automix takes: a CUT, an AUTO (it starts on the beat), or one of the two, picked anew for each take.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "lowercase"))]
pub enum Take {
    Cut,
    #[default]
    Auto,
    Random,
}

impl FromStr for Take {
    type Err = String;

    fn from_str(s: &str) -> Result<Take, String> {
        match s {
            "cut" => Ok(Take::Cut),
            "auto" => Ok(Take::Auto),
            "random" => Ok(Take::Random),
            _ => Err(format!("{}: cut, auto or random", s)),
        }
    }
}

/// An ME that runs itself: another background on preview, taken on the beat after `gap`, the way `take` says.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Automix {
    pub gap: Gap,
    #[serde(default)]
    pub take: Take,
}

impl Default for Automix {
    /// Every 16 beats, an AUTO.
    fn default() -> Automix {
        Automix { gap: Gap::Every(TakeLength::Bars(NonZeroU8::new(4).unwrap())), take: Take::Auto }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn take_lengths_are_one_two_or_bars() {
        for (beats, ok) in [(1, true), (2, true), (3, false), (4, true), (6, false), (12, true), (0, false), (1020, true), (1024, false)] {
            assert_eq!(TakeLength::try_from(beats).is_ok(), ok, "{}", beats);
        }
        assert_eq!("8".parse::<TakeLength>(), Ok(TakeLength::Bars(NonZeroU8::new(2).unwrap())));
        assert_eq!(TakeLength::try_from(12).unwrap().beats(), 12);
        assert!("x".parse::<TakeLength>().is_err());
        let between = TakeLength::between(TakeLength::TwoBeats, TakeLength::try_from(16).unwrap());
        assert_eq!(between.iter().map(|l| l.beats()).collect::<Vec<_>>(), [2, 4, 8, 12, 16]);
    }

    #[test]
    fn gaps_from_the_command_line_and_json() {
        assert_eq!("8".parse::<Gap>(), Ok(Gap::Every(TakeLength::try_from(8).unwrap())));
        assert_eq!("2-16".parse::<Gap>(), Gap::random(TakeLength::TwoBeats, TakeLength::try_from(16).unwrap()));
        assert!("16-2".parse::<Gap>().is_err(), "the shorter first");
        assert!("3".parse::<Gap>().is_err() && "2-6".parse::<Gap>().is_err());
        let a: Automix = serde_json::from_value(json!({"gap": {"every": 8}, "take": "auto"})).unwrap();
        assert_eq!(serde_json::to_value(a).unwrap(), json!({"gap": {"every": 8}, "take": "auto"}));
        let r: Automix = serde_json::from_value(json!({"gap": {"random": {"min": 2, "max": 16}}})).unwrap();
        assert_eq!((r.take, r.gap.lengths().len()), (Take::Auto, 5), "AUTO unless said");
        for wrong in [json!({"gap": {"every": 7}}), json!({"gap": {"random": {"min": 16, "max": 2}}}), json!({"gap": {"every": 8}, "take": "fade"})] {
            assert!(serde_json::from_value::<Automix>(wrong.clone()).is_err(), "{}", wrong);
        }
    }

    #[test]
    fn a_random_gap_draws_evenly() {
        let gap: Gap = "4-16".parse().unwrap();
        let mut counts = [0; 4];
        for k in 0..400 {
            let length = gap.length(k as f64 / 400.0);
            counts[(length.beats() / 4 - 1) as usize] += 1;
        }
        assert_eq!(counts, [100; 4]);
        assert_eq!(gap.length(0.999_999).beats(), 16);
    }
}
