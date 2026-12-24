//! A frame rate as a fraction (`FrameRate`: 50/1, 60000/1001) and a moment as a whole number of frames at a rate
//! (`FrameTime`). A frame's moment is computed from its number, never added up frame by frame, so frame 1 000 000
//! at 59.94 is as exact as frame 1.

use std::time::Duration;

/// Frames per second as `num / den`, reduced: 50/1, 60000/1001 (59.94), 25/2.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct FrameRate {
    num: u32,
    den: u32,
}

const fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

impl FrameRate {
    /// `num / den` frames a second (both above 0).
    pub const fn new(num: u32, den: u32) -> FrameRate {
        assert!(num > 0 && den > 0, "a frame rate is above 0");
        let g = gcd(num, den);
        FrameRate { num: num / g, den: den / g }
    }

    /// `n` frames a second.
    pub const fn per_second(n: u32) -> FrameRate {
        FrameRate::new(n, 1)
    }

    /// A rate given as a number: whole numbers as they are, the NTSC rates (59.94, 29.97, 23.976 or 23.98, 47.95,
    /// 119.88) as n·1000/1001, others to a thousandth (12.5: 25/2). None: not above 0, or not a number.
    pub fn from_fps(fps: f64) -> Option<FrameRate> {
        if !fps.is_finite() || fps <= 0.0 || fps > 100_000.0 {
            return None;
        }
        if (fps - fps.round()).abs() < 1e-6 {
            return Some(FrameRate::per_second(fps.round() as u32));
        }
        let ntsc = (fps * 1.001).round();
        if ntsc >= 1.0 && (fps - ntsc * 1000.0 / 1001.0).abs() < 0.01 {
            return Some(FrameRate::new(ntsc as u32 * 1000, 1001));
        }
        let milli = (fps * 1000.0).round() as u32;
        (milli > 0).then(|| FrameRate::new(milli, 1000))
    }

    /// "50", "59.94", "60000/1001" (also as `str::parse`).
    pub fn parse(s: &str) -> Option<FrameRate> {
        let s = s.trim();
        match s.split_once('/') {
            Some((n, d)) => {
                let (n, d): (u32, u32) = (n.trim().parse().ok()?, d.trim().parse().ok()?);
                (n > 0 && d > 0).then(|| FrameRate::new(n, d))
            }
            None => FrameRate::from_fps(s.parse().ok()?),
        }
    }

    pub fn num(self) -> u32 {
        self.num
    }

    pub fn den(self) -> u32 {
        self.den
    }

    /// Frames a second as a number (59.94005994…).
    pub fn fps(self) -> f64 {
        self.num as f64 / self.den as f64
    }

    /// One frame period (to the nanosecond).
    pub fn period(self) -> Duration {
        FrameTime::new(1, self).since_zero()
    }

    /// As a person writes it: "50", "59.94", "23.98" (two decimals at most; `from_fps` reads it back as this rate).
    /// How many refreshes of a display at `hz` a frame lasts, if it is a whole number (59.94 Hz counts as 60).
    pub fn refreshes(self, hz: f64) -> Option<u32> {
        let fps = self.fps();
        let per_frame = (hz / fps).round();
        (per_frame >= 1.0 && (hz - per_frame * fps).abs() <= 0.1 * per_frame).then_some(per_frame as u32)
    }

    pub fn to_fps_2(self) -> f64 {
        (self.fps() * 100.0).round() / 100.0
    }
}

/// 60 frames a second (the frame protocol's rate).
impl Default for FrameRate {
    fn default() -> FrameRate {
        FrameRate::per_second(60)
    }
}

impl std::str::FromStr for FrameRate {
    type Err = String;
    fn from_str(s: &str) -> Result<FrameRate, String> {
        FrameRate::parse(s).ok_or_else(|| format!("not a frame rate: {}", s))
    }
}

impl std::fmt::Display for FrameRate {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}", self.to_fps_2())
    }
}

/// As a person writes it: a number (50, 59.94).
#[cfg(feature = "serde")]
impl serde::Serialize for FrameRate {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if self.den == 1 {
            s.serialize_u32(self.num)
        } else {
            s.serialize_f64(self.to_fps_2())
        }
    }
}

/// From a number (50, 59.94) or a text ("60000/1001").
#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for FrameRate {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<FrameRate, D::Error> {
        struct Visitor;
        impl serde::de::Visitor<'_> for Visitor {
            type Value = FrameRate;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a frame rate (50, 59.94, \"60000/1001\")")
            }
            fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<FrameRate, E> {
                FrameRate::from_fps(v).ok_or_else(|| E::custom(format!("not a frame rate: {}", v)))
            }
            fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<FrameRate, E> {
                self.visit_f64(v as f64)
            }
            fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<FrameRate, E> {
                self.visit_f64(v as f64)
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<FrameRate, E> {
                FrameRate::parse(v).ok_or_else(|| E::custom(format!("not a frame rate: {}", v)))
            }
        }
        d.deserialize_any(Visitor)
    }
}

/// Frame `frame` at `rate`: `frame · den / num` seconds after frame 0.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct FrameTime {
    pub frame: i64,
    pub rate: FrameRate,
}

impl FrameTime {
    pub const fn new(frame: i64, rate: FrameRate) -> FrameTime {
        FrameTime { frame, rate }
    }

    /// The frame nearest to `seconds`.
    pub fn nearest(rate: FrameRate, seconds: f64) -> FrameTime {
        FrameTime::new((seconds * rate.num as f64 / rate.den as f64).round() as i64, rate)
    }

    /// Seconds after frame 0: the frame number times the period, in one division (frame k at 60/1 is exactly
    /// `k as f64 / 60.0`).
    pub fn seconds(self) -> f64 {
        self.frame as f64 * self.rate.den as f64 / self.rate.num as f64
    }

    /// The time after frame 0 (frames before it: zero), to the nanosecond.
    pub fn since_zero(self) -> Duration {
        let ns = self.frame.max(0) as i128 * self.rate.den as i128 * 1_000_000_000 / self.rate.num as i128;
        Duration::from_nanos(ns as u64)
    }

    /// `n` frames later (earlier: below 0).
    pub fn plus(self, n: i64) -> FrameTime {
        FrameTime::new(self.frame + n, self.rate)
    }

    /// Seconds from `earlier` to this one; at the same rate from the frame numbers.
    pub fn seconds_since(self, earlier: FrameTime) -> f64 {
        if self.rate == earlier.rate {
            FrameTime::new(self.frame - earlier.frame, self.rate).seconds()
        } else {
            self.seconds() - earlier.seconds()
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn whole_refreshes() {
        let r = super::FrameRate::per_second;
        assert_eq!(r(60).refreshes(60.0), Some(1));
        assert_eq!(r(60).refreshes(59.94), Some(1));
        assert_eq!(r(60).refreshes(120.0), Some(2));
        assert_eq!(r(50).refreshes(60.0), None);
    }

    use super::*;

    #[test]
    fn rates_read_as_people_write_them() {
        let ntsc = FrameRate::new(60000, 1001);
        assert_eq!(FrameRate::parse("60"), Some(FrameRate::per_second(60)));
        assert_eq!(FrameRate::parse("59.94"), Some(ntsc));
        assert_eq!(FrameRate::parse(" 60000 / 1001 "), Some(ntsc));
        assert_eq!(FrameRate::parse("29.97"), Some(FrameRate::new(30000, 1001)));
        assert_eq!(FrameRate::parse("23.976"), Some(FrameRate::new(24000, 1001)));
        assert_eq!(FrameRate::parse("23.98"), Some(FrameRate::new(24000, 1001)));
        assert_eq!(FrameRate::parse("12.5"), Some(FrameRate::new(25, 2)));
        assert_eq!(FrameRate::parse("120/2"), Some(FrameRate::per_second(60)), "reduced");
        for bad in ["0", "-50", "x", "1/0", "", "inf"] {
            assert_eq!(FrameRate::parse(bad), None, "{}", bad);
        }
        for r in [ntsc, FrameRate::new(24000, 1001), FrameRate::per_second(50), FrameRate::new(25, 2)] {
            assert_eq!(FrameRate::from_fps(r.to_fps_2()), Some(r), "{} reads back", r);
        }
        assert_eq!(ntsc.to_string(), "59.94");
        assert_eq!(ntsc.period(), Duration::from_nanos(16_683_333));
    }

    #[test]
    fn a_frame_moment_comes_from_its_number() {
        let ntsc = FrameRate::new(60000, 1001);
        assert_eq!(FrameTime::new(60000, ntsc).seconds(), 1001.0);
        assert_eq!(FrameTime::new(60000 * 3600, ntsc).since_zero(), Duration::from_secs(1001 * 3600), "an hour of frames, to the nanosecond");
        assert_eq!(FrameTime::nearest(ntsc, 1001.0), FrameTime::new(60000, ntsc));
        assert_eq!(FrameTime::new(10, FrameRate::per_second(50)).seconds_since(FrameTime::new(4, FrameRate::per_second(50))), 6.0 / 50.0);
        // frame k at a whole rate n is exactly k / n
        for n in [25, 30, 50, 60] {
            for k in 0..10_000 {
                assert_eq!(FrameTime::new(k, FrameRate::per_second(n)).seconds().to_bits(), (k as f64 / n as f64).to_bits());
            }
        }
    }
}
