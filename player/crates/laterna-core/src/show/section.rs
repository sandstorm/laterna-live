//! `Section`: what an output shows of its ME's picture. An ME may be larger than any display (a surface over several
//! of them, spread in a room); each output then shows a rectangle of it, turned by any angle.

use serde::{Deserialize, Serialize};

/// A rectangle on an ME's picture, in its pixels from the top left. The output shows it upright and as large as it
/// fits, black where the section reaches over the picture's edge. As JSON: `{"x": 960, "y": 540, "width": 1920,
/// "height": 1080, "angle": 12.5}` (no angle: 0).
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(try_from = "SectionJson", into = "SectionJson")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(as = "SectionJson"))]
pub struct Section {
    centre: (f64, f64),
    size: (f64, f64),
    angle: Angle,
}

/// Degrees clockwise, 0 up to 360.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Angle(f64);

impl Angle {
    pub fn degrees(degrees: f64) -> Angle {
        Angle(if degrees.is_finite() { degrees.rem_euclid(360.0) % 360.0 } else { 0.0 })
    }

    pub fn get(self) -> f64 {
        self.0
    }
}

impl Section {
    /// the shortest side a section may have (pixels)
    pub const SMALLEST: f64 = 16.0;
    /// how far from the picture's top left a centre or a side may be (pixels); more is a slip of the hand
    const FARTHEST: f64 = 65_536.0;

    /// None: a number is no pixel (infinite, or far off).
    pub fn new(centre: (f64, f64), size: (f64, f64), angle: Angle) -> Option<Section> {
        let is_near = |v: f64| v.abs() <= Section::FARTHEST;
        if ![centre.0, centre.1, size.0, size.1].into_iter().all(is_near) {
            return None;
        }
        Some(Section { centre, size: (size.0.max(Section::SMALLEST), size.1.max(Section::SMALLEST)), angle })
    }

    /// All of a picture of `size`.
    pub fn whole(size: (i32, i32)) -> Section {
        let size = (size.0 as f64, size.1 as f64);
        Section { centre: (size.0 / 2.0, size.1 / 2.0), size, angle: Angle::default() }
    }

    pub fn centre(&self) -> (f64, f64) {
        self.centre
    }

    /// Width and height before it is turned: the output's own.
    pub fn size(&self) -> (f64, f64) {
        self.size
    }

    pub fn angle(&self) -> Angle {
        self.angle
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename = "Section"))]
pub struct SectionJson {
    /// its centre
    pub x: f64,
    pub y: f64,
    /// before it is turned
    pub width: f64,
    pub height: f64,
    /// degrees clockwise
    #[serde(default)]
    pub angle: f64,
}

impl TryFrom<SectionJson> for Section {
    type Error = String;

    fn try_from(json: SectionJson) -> Result<Section, String> {
        Section::new((json.x, json.y), (json.width, json.height), Angle::degrees(json.angle)).ok_or_else(|| format!("section {}: a number is too large", serde_json::to_string(&json).unwrap_or_default()))
    }
}

impl From<Section> for SectionJson {
    fn from(section: Section) -> SectionJson {
        SectionJson { x: section.centre.0, y: section.centre.1, width: section.size.0, height: section.size.1, angle: section.angle.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn json_round_trip() {
        let section: Section = serde_json::from_value(json!({"x": 960, "y": 540, "width": 1920, "height": 1080, "angle": -90})).unwrap();
        assert_eq!((section.centre(), section.size(), section.angle().get()), ((960.0, 540.0), (1920.0, 1080.0), 270.0));
        assert_eq!(serde_json::from_value::<Section>(serde_json::to_value(section).unwrap()).unwrap(), section);
        let straight: Section = serde_json::from_value(json!({"x": 960, "y": 540, "width": 1920, "height": 1080})).unwrap();
        assert_eq!(straight, Section::whole((1920, 1080)));
    }

    #[test]
    fn numbers_that_make_no_section() {
        assert_eq!(Section::new((0.0, 0.0), (1.0, -5.0), Angle::default()).unwrap().size(), (16.0, 16.0));
        assert_eq!(Section::new((f64::NAN, 0.0), (100.0, 100.0), Angle::default()), None);
        assert_eq!(Section::new((0.0, 1e9), (100.0, 100.0), Angle::default()), None);
        assert_eq!(Angle::degrees(f64::INFINITY), Angle::default());
        assert_eq!(Angle::degrees(-1e-20).get(), 0.0, "never 360");
    }
}
