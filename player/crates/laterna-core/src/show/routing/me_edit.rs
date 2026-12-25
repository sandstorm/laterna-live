//! `MeEdit`: an ME as a new routing asks for it, and as it is saved with it; what an ME may be (`check`), its measures
//! (`PictureSide`, `DskCount`).

use std::ops::RangeInclusive;

use laterna_algo_frametime::FrameRate;
use laterna_show_types::ids::{MeName, MAX_DSKS};

const MAX_MES: usize = 8;
const MAX_NAME: usize = 24;
/// The width and the height an ME can be given.
const SIDES: RangeInclusive<i32> = 16..=8192;
/// The frames per second the show, or an ME, can be given.
pub const FRAME_RATES: RangeInclusive<f64> = 1.0..=240.0;

/// An ME as it is to be saved: its name before (None: a new ME), its name, size, DSKs and frame rate (None: not
/// set, the show's). Its JSON is that of show.json's "mes", with "was".
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct MeEdit {
    pub was: Option<MeName>,
    pub name: MeName,
    pub width: Option<PictureSide>,
    pub height: Option<PictureSide>,
    pub dsks: Option<DskCount>,
    #[cfg_attr(feature = "ts", ts(as = "Option<f64>"))]
    pub frame_rate: Option<FrameRate>,
}

/// The width or the height of an ME's picture, in pixels: a whole number above 0.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "f64", into = "i32")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(as = "i32"))]
pub struct PictureSide(i32);

impl PictureSide {
    /// None: `pixels` is not above 0.
    pub fn new(pixels: i32) -> Option<PictureSide> {
        (pixels > 0).then_some(PictureSide(pixels))
    }

    pub fn pixels(self) -> i32 {
        self.0
    }
}

impl TryFrom<f64> for PictureSide {
    type Error = String;
    fn try_from(pixels: f64) -> Result<PictureSide, String> {
        let whole = Some(pixels as i32).filter(|&whole| f64::from(whole) == pixels);
        whole.and_then(PictureSide::new).ok_or(format!("an ME's width and height are {} to {}", SIDES.start(), SIDES.end()))
    }
}

impl From<PictureSide> for i32 {
    fn from(side: PictureSide) -> i32 {
        side.0
    }
}

/// How many DSKs an ME has: at most `MAX_DSKS`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "f64", into = "u8")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(as = "u8"))]
pub struct DskCount(u8);

impl DskCount {
    /// An ME's that does not say.
    pub const USUAL: DskCount = DskCount(2);

    /// None: more than an ME can have.
    pub fn new(count: usize) -> Option<DskCount> {
        (count <= MAX_DSKS).then_some(DskCount(count as u8))
    }

    pub fn get(self) -> usize {
        self.0.into()
    }
}

impl TryFrom<f64> for DskCount {
    type Error = String;
    fn try_from(count: f64) -> Result<DskCount, String> {
        let whole = Some(count as usize).filter(|&whole| whole as f64 == count);
        whole.and_then(DskCount::new).ok_or(format!("dsks: at most {}", MAX_DSKS))
    }
}

impl From<DskCount> for u8 {
    fn from(count: DskCount) -> u8 {
        count.0
    }
}

/// Checks the MEs asked for: how many, their names (1 to `MAX_NAME` characters, no word show.json reserves, no two alike), sizes and
/// frame rates.
pub fn check_mes(mes: &[MeEdit]) -> Result<(), String> {
    if mes.is_empty() {
        return Err("at least one ME".into());
    }
    if mes.len() > MAX_MES {
        return Err(format!("at most {} MEs", MAX_MES));
    }
    let name_of = |me: &MeEdit| me.name.as_str().trim().to_string();
    for (i, me) in mes.iter().enumerate() {
        let name = name_of(me);
        if name.is_empty() || name.chars().count() > MAX_NAME || name == "*" || name == "internal" {
            return Err(format!("\"{}\": an ME's name has 1 to {} characters", name, MAX_NAME));
        }
        if mes[..i].iter().any(|other| name_of(other) == name) {
            return Err(format!("two MEs are called {}", name));
        }
        for (side, what) in [(me.width, "width"), (me.height, "height")] {
            if !side.is_some_and(|side| SIDES.contains(&side.pixels())) {
                return Err(format!("{}: {} is {} to {}", name, what, SIDES.start(), SIDES.end()));
            }
        }
        if me.frame_rate.is_some_and(|rate| !FRAME_RATES.contains(&rate.fps())) {
            return Err(format!("{}: the frame rate is {} to {}", name, FRAME_RATES.start(), FRAME_RATES.end()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};

    use super::*;

    fn read(me: Value) -> Result<MeEdit, String> {
        serde_json::from_value(me).map_err(|e| e.to_string())
    }

    fn me(name: &str, width: i32) -> MeEdit {
        read(json!({"was": null, "name": name, "width": width, "height": 100})).unwrap()
    }

    #[test]
    fn mes_refused() {
        assert_eq!(check_mes(&[me("A", 16), me("B", 8192)]), Ok(()));
        let faster = MeEdit { frame_rate: Some(FrameRate::per_second(241)), ..me("A", 100) };
        let no_width = MeEdit { width: None, ..me("A", 100) };
        let nine: Vec<MeEdit> = (0..9).map(|i| me(&format!("ME {i}"), 100)).collect();
        let long = "x".repeat(25);
        let cases = [(vec![], "at least one"), (nine, "at most 8 MEs"), (vec![me("A", 100), me("A ", 100)], "two MEs"), (vec![me(" ", 100)], "name"), (vec![me("internal", 100)], "name"),
            (vec![me("*", 100)], "name"), (vec![me(&long, 100)], "name"), (vec![me("A", 9)], "A: width is 16 to 8192"), (vec![me("A", 8193)], "width"), (vec![no_width], "width"), (vec![faster], "frame rate is 1 to 240")];
        for (mes, why) in cases {
            assert!(check_mes(&mes).unwrap_err().contains(why), "{}", why);
        }
    }

    #[test]
    fn a_wrong_measure_is_said_in_words() {
        for (key, value, why) in [("height", json!(1080.5), "width and height are 16 to 8192"), ("width", json!(-3), "width and height"), ("dsks", json!(9), "at most 8"), ("dsks", json!(-1), "at most 8"), ("frameRate", json!(0), "not a frame rate")] {
            let mut edited = json!({"was": null, "name": "A", "width": 100, "height": 100});
            edited[key] = value;
            assert!(read(edited).unwrap_err().contains(why), "{} {}", key, why);
        }
    }

    #[test]
    fn json_as_it_comes() {
        let json = json!({"was": "A", "name": "B", "width": 1920, "height": 1080, "dsks": 3, "frameRate": null});
        assert_eq!(serde_json::to_value(read(json.clone()).unwrap()).unwrap(), json);
    }
}
