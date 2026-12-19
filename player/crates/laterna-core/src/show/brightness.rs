//! `Brightness`: how bright an ME sends its picture out, 0..1 (the fader at the strip's right, the APC's last one).

use serde::{Deserialize, Serialize};

/// 0 (black) ..= 1 (as it is); anything else is clamped, NaN is full. As JSON: the number.
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug, Serialize, Deserialize)]
#[serde(from = "f32", into = "f32")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(as = "f32"))]
pub struct Brightness(f32);

impl Brightness {
    pub const FULL: Brightness = Brightness(1.0);

    pub fn new(value: f32) -> Brightness {
        Brightness(if value.is_nan() { 1.0 } else { value.clamp(0.0, 1.0) })
    }

    pub fn get(self) -> f32 {
        self.0
    }

    /// Rounded to a thousandth (as the state file keeps it).
    pub fn rounded(self) -> Brightness {
        Brightness((self.0 * 1000.0).round() / 1000.0)
    }
}

impl Default for Brightness {
    fn default() -> Brightness {
        Brightness::FULL
    }
}

impl From<f32> for Brightness {
    fn from(value: f32) -> Brightness {
        Brightness::new(value)
    }
}

impl From<Brightness> for f32 {
    fn from(brightness: Brightness) -> f32 {
        brightness.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn between_black_and_full() {
        assert_eq!(Brightness::new(1.5), Brightness::FULL);
        assert_eq!(Brightness::new(-1.0).get(), 0.0);
        assert_eq!(Brightness::new(f32::NAN), Brightness::FULL);
        assert_eq!(serde_json::from_str::<Brightness>("3").unwrap(), Brightness::FULL, "clamped when read");
        assert_eq!(serde_json::to_string(&Brightness::new(0.5)).unwrap(), "0.5");
        assert_eq!(Brightness::new(0.4217).rounded().get(), 0.422);
    }
}
