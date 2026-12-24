//! The colour wheel: the colours of a scene connected by a `Harmony`, so that its main colour turns all of them.
//!
//! A scene names its colours by what they are for (`ColorRole`): `colA` the main colour, `colB` the second, `colC` the
//! accent, `colBg` the background. Connected, each keeps its own strength and brightness and takes its hue from the
//! main colour: a dark background stays dark, white stays white.

use crate::show::ids::ControlName;
use serde::{Deserialize, Serialize};

use laterna_source::{Param, ParamKind, ParamValue};

use super::hue::{hsv, rgb};

/// red, green, blue, opacity: 0..1 each
pub(super) type Color = [f64; 4];

/// What a colour of a scene is for.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ColorRole {
    Main,
    Second,
    Accent,
    Background,
}

impl ColorRole {
    /// By the control's name, as every kind of scene writes it: `colA` (ISF), `shader/colA` (a shader's uniform),
    /// `colA R|colA G|colA B` (a patch's three variables). None: a colour without a role.
    pub fn of(name: &ControlName) -> Option<ColorRole> {
        let own = name.as_str().split('|').next()?.trim_start_matches("shader/").trim_end_matches(" R");
        match own {
            "colA" => Some(ColorRole::Main),
            "colB" => Some(ColorRole::Second),
            "colC" => Some(ColorRole::Accent),
            "colBg" => Some(ColorRole::Background),
            _ => None,
        }
    }
}

/// How the colours of a scene go together.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
pub enum Harmony {
    /// neighbours on the wheel
    Similar,
    /// one hue
    Monochrome,
    /// the opposite
    Complementary,
    /// the two neighbours of the opposite
    SplitComplementary,
    /// a third of the wheel apart
    Triad,
}

impl Harmony {
    /// How far the hue of `role` is from the main colour's, in turns of the wheel.
    pub(super) fn turn(self, role: ColorRole) -> f64 {
        let (second, accent) = match self {
            Harmony::Similar => (30.0, -30.0),
            Harmony::Monochrome => (0.0, 0.0),
            Harmony::Complementary => (180.0, 150.0),
            Harmony::SplitComplementary => (150.0, 210.0),
            Harmony::Triad => (120.0, 240.0),
        };
        match role {
            ColorRole::Main | ColorRole::Background => 0.0,
            ColorRole::Second => second / 360.0,
            ColorRole::Accent => accent / 360.0,
        }
    }
}

/// `color` as strong, bright and opaque as it is, in the hue `hue` (0..1, once around).
pub(super) fn in_hue(color: Color, hue: f64) -> Color {
    let (_, strong, bright) = hsv(color);
    let [r, g, b] = rgb(hue.rem_euclid(1.0), strong, bright);
    [r, g, b, color[3]]
}

/// The colours of a scene that have a role, as they are set.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct ColorWheel {
    colors: Vec<(ControlName, ColorRole, Color)>,
}

impl ColorWheel {
    /// The colours among `params`, at their defaults.
    pub fn of(params: &[Param]) -> ColorWheel {
        let colors = params.iter().filter(|param| param.kind == ParamKind::Color);
        let named = |param: &Param| {
            let name = ControlName::of(param);
            let role = ColorRole::of(&name)?;
            Some((name, role, param.default.as_color()?))
        };
        ColorWheel { colors: colors.filter_map(named).collect() }
    }

    /// The control `name` was set to `value` (another than one of its colours: nothing).
    pub fn set(&mut self, name: &ControlName, value: &ParamValue) {
        let Some(color) = value.as_color() else { return };
        if let Some(entry) = self.colors.iter_mut().find(|(own, ..)| own == name) {
            entry.2 = color;
        }
    }

    /// Its colours as they are set: control, role, colour.
    pub(super) fn colors(&self) -> impl Iterator<Item = (&ControlName, ColorRole, Color)> {
        self.colors.iter().map(|(name, role, color)| (name, *role, *color))
    }

    /// What the colour `name` is for and how it is set (None: not one of its colours).
    pub(super) fn color(&self, name: &ControlName) -> Option<(ColorRole, Color)> {
        self.colors().find(|(own, ..)| *own == name).map(|(_, role, color)| (role, color))
    }

    /// Its colours as they are set, as values of their controls.
    pub fn values(&self) -> impl Iterator<Item = (ControlName, ParamValue)> + '_ {
        self.colors.iter().map(|(name, _, color)| (name.clone(), ParamValue::Color(*color)))
    }

    /// The colours connected by `harmony`; `moving`: the values that follow the beat or the sound, as they are now (the main colour
    /// among them turns the others). Empty without a main colour.
    pub fn connected(&self, harmony: Harmony, moving: &[(ControlName, ParamValue)]) -> Vec<(ControlName, ParamValue)> {
        let now = |name: &ControlName, set: Color| moving.iter().find(|(moved, _)| moved == name).and_then(|(_, value)| value.as_color()).unwrap_or(set);
        let Some(main) = self.colors.iter().find(|(_, role, _)| *role == ColorRole::Main).map(|(name, _, set)| hsv(now(name, *set)).0) else { return vec![] };
        let others = self.colors.iter().filter(|(_, role, _)| *role != ColorRole::Main);
        others.map(|(name, role, set)| (name.clone(), ParamValue::Color(in_hue(now(name, *set), main + harmony.turn(*role))))).collect()
    }

    /// The main colour turned so that the colour `name`, connected by `harmony`, has the hue of `color`: its control and value.
    /// None: `name` is the main colour itself or has no role, or `color` is a grey (no hue).
    pub fn main_for(&self, harmony: Harmony, name: &ControlName, color: Color) -> Option<(ControlName, ParamValue)> {
        let role = self.colors.iter().find(|(own, ..)| own == name)?.1;
        let (hue, strong, bright) = hsv(color);
        if role == ColorRole::Main || strong < 0.02 || bright < 0.02 {
            return None;
        }
        let (main, _, set) = self.colors.iter().find(|(_, role, _)| *role == ColorRole::Main)?;
        Some((main.clone(), ParamValue::Color(in_hue(*set, hue - harmony.turn(role)))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn color(name: &str, value: Color) -> Param {
        Param { name: name.into(), label: name.into(), kind: ParamKind::Color, default: ParamValue::Color(value) }
    }

    fn near(a: &ParamValue, b: Color) -> bool {
        (0..4).all(|k| (a.as_color().unwrap()[k] - b[k]).abs() < 1e-9)
    }

    #[test]
    fn a_colour_by_its_name() {
        for name in ["colB", "shader/colB", "colB R|colB G|colB B"] {
            assert_eq!(ColorRole::of(&name.into()), Some(ColorRole::Second), "{}", name);
        }
        assert_eq!(ColorRole::of(&"shader/colBg".into()), Some(ColorRole::Background));
        assert_eq!(ColorRole::of(&"tint".into()), None);
    }

    #[test]
    fn the_main_colour_turns_the_others() {
        let params = [color("colA", [1.0, 0.0, 0.0, 1.0]), color("colB", [0.0, 0.5, 0.0, 0.7]), color("colC", [1.0; 4]), color("colBg", [0.0, 0.0, 0.1, 1.0]), color("tint", [0.0, 1.0, 0.0, 1.0])];
        let mut wheel = ColorWheel::of(&params);
        let triad = wheel.connected(Harmony::Triad, &[]);
        assert_eq!(triad.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["colB", "colC", "colBg"], "tint has no role");
        assert!(near(&triad[0].1, [0.0, 0.5, 0.0, 0.7]), "green: a third from red, as dark and as opaque as it was");
        assert!(near(&triad[1].1, [1.0; 4]), "white stays white");
        assert!(near(&triad[2].1, [0.1, 0.0, 0.0, 1.0]), "the background in the main hue, still dark");
        // the main colour on the beat
        let blue = [("colA".into(), ParamValue::Color([0.0, 0.0, 1.0, 1.0]))];
        assert!(near(&wheel.connected(Harmony::Triad, &blue)[0].1, [0.5, 0.0, 0.0, 0.7]));
        // the second colour turned: the main one goes along
        let (name, main) = wheel.main_for(Harmony::Complementary, &"colB".into(), [0.0, 0.0, 1.0, 1.0]).unwrap();
        assert!(name == "colA" && near(&main, [1.0, 1.0, 0.0, 1.0]), "yellow, the opposite of blue");
        wheel.set(&"colA".into(), &main);
        assert!(near(&wheel.connected(Harmony::Complementary, &[])[0].1, [0.0, 0.0, 0.5, 0.7]));
        assert_eq!(wheel.main_for(Harmony::Triad, &"colB".into(), [1.0; 4]), None, "white has no hue");
        assert!(ColorWheel::of(&params[1..]).connected(Harmony::Triad, &[]).is_empty(), "no main colour");
    }
}
