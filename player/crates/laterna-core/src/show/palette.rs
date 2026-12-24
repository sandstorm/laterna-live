//! `Palette`: the colours an ME keeps from scene to scene ("keep colours"), taken from the scene on program when it was
//! switched on.
//!
//! Every scene the ME shows has its colours exactly as the palette has them, by what they are for (`ColorRole`). What moves
//! the palette's colours (the beat, the sound) and how they are connected goes along. The scenes' own colours stay stored
//! as they are.

use laterna_show_types::ids::ControlName;
use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

use laterna_source::ParamValue;

use laterna_show_types::colour::{Color, ColorRole, ColorWheel, Harmony, in_hue};
use laterna_show_types::colour::hue::{hsv, rgb};
use laterna_show_types::controls::{Animation, Animations};

/// Darker or greyer than this a colour has no hue to turn the others to.
const NO_HUE: f64 = 0.02;

/// Whether an ME keeps its colours.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
pub enum KeepsColors {
    /// each scene in its own
    #[default]
    Off,
    /// from the next scene on program that has colours
    Waiting,
    On,
}

/// One colour of a palette.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
struct KeptColor {
    /// the control it comes from (random colours are drawn by its name: the same ones as there)
    name: ControlName,
    color: Color,
    /// what moves it (one this version cannot read: none)
    #[serde(default, deserialize_with = "readable", skip_serializing_if = "Option::is_none")]
    animation: Option<Animation>,
}

fn readable<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Animation>, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(from)?).ok())
}

/// The colours an ME keeps. In state.json: `{"colors": {"main": {"name", "color", "animation"}, …},
/// "harmony": "triad", "level": 1}`.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Palette {
    colors: BTreeMap<ColorRole, KeptColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    harmony: Option<Harmony>,
    /// how strongly the beat and the sound move them (the scene's `audio`)
    level: f64,
}

/// A palette's moving colours as they are now.
pub type Moving = Vec<(ColorRole, Color)>;

impl Palette {
    /// The colours of a scene as they are set, what moves them and how they are connected. None: it has no main colour.
    pub fn of(wheel: &ColorWheel, animations: &Animations, harmony: Option<Harmony>, level: f64) -> Option<Palette> {
        let mut colors = BTreeMap::new();
        for (name, role, color) in wheel.colors() {
            colors.entry(role).or_insert(KeptColor { name: name.clone(), color, animation: animations.get(name).copied() });
        }
        colors.contains_key(&ColorRole::Main).then_some(Palette { colors, harmony, level })
    }

    /// No colours yet: those of the next scene on program that has some.
    pub fn waiting() -> Palette {
        Palette { colors: BTreeMap::new(), harmony: None, level: 1.0 }
    }

    pub fn is_waiting(&self) -> bool {
        self.colors.is_empty()
    }

    pub fn harmony(&self) -> Option<Harmony> {
        self.harmony
    }

    pub fn with_harmony(self, harmony: Option<Harmony>) -> Palette {
        Palette { harmony, ..self }
    }

    /// The colours that move, now: `value(animation, name, level)` is what an animation makes of the colour `name`.
    pub fn moving(&self, value: impl Fn(&Animation, &ControlName, f64) -> ParamValue) -> Moving {
        let now = |(role, kept): (&ColorRole, &KeptColor)| Some((*role, value(kept.animation.as_ref()?, &kept.name, self.level).as_color()?));
        self.colors.iter().filter_map(now).collect()
    }

    /// What moves the colour for `role`.
    pub fn animation(&self, role: ColorRole) -> Option<Animation> {
        self.colors.get(&role)?.animation
    }

    /// The colours of the scene `wheel` in this palette, every one of them. `moving`: the palette's own that move, as they
    /// are now.
    pub fn applied(&self, wheel: &ColorWheel, moving: &Moving) -> Vec<(ControlName, ParamValue)> {
        wheel.colors().map(|(name, role, own)| (name.clone(), ParamValue::Color(self.shade(role, own, moving)))).collect()
    }

    /// The colour `own` of a scene, for `role`, in this palette (its opacity stays).
    fn shade(&self, role: ColorRole, own: Color, moving: &Moving) -> Color {
        let turned = |color: Color| match (self.harmony, self.now(ColorRole::Main, moving)) {
            (Some(harmony), Some(main)) if role != ColorRole::Main => in_hue(color, hsv(main).0 + harmony.turn(role)),
            _ => color,
        };
        if let Some(kept) = self.now(role, moving) {
            let [r, g, b, _] = turned(kept);
            return [r, g, b, own[3]];
        }
        // a role the palette lacks: the hue of the nearest one, as bright as the scene has it (two colours stay two); a
        // background is never lit by a foreground's colour
        let instead: &[ColorRole] = match role {
            ColorRole::Main | ColorRole::Background => &[],
            ColorRole::Second => &[ColorRole::Main],
            ColorRole::Accent => &[ColorRole::Second, ColorRole::Main],
        };
        let Some(near) = instead.iter().find_map(|role| self.now(*role, moving)) else { return own };
        let (hue, strong, _) = hsv(turned(near));
        let [r, g, b] = rgb(hue, strong, hsv(own).2);
        [r, g, b, own[3]]
    }

    /// The colour for `role` as it is now.
    fn now(&self, role: ColorRole, moving: &Moving) -> Option<Color> {
        let kept = self.colors.get(&role)?;
        Some(moving.iter().find(|(moved, _)| *moved == role).map_or(kept.color, |(_, color)| *color))
    }

    /// With the colour `name` of the scene `wheel` set to `color` (connected: the main one turns so that it gets that hue).
    pub fn with_color(mut self, wheel: &ColorWheel, name: &ControlName, color: Color) -> Palette {
        let Some((role, _)) = wheel.color(name) else { return self };
        if let (Some(harmony), Some(main)) = (self.harmony, self.colors.get_mut(&ColorRole::Main)) {
            let (hue, strong, bright) = hsv(color);
            if role != ColorRole::Main && strong >= NO_HUE && bright >= NO_HUE {
                main.color = in_hue(main.color, hue - harmony.turn(role));
            }
        }
        let animation = self.colors.remove(&role).and_then(|kept| kept.animation);
        self.colors.insert(role, KeptColor { name: name.clone(), color, animation });
        self
    }

    /// With the colour `name` of the scene `wheel` moved by `animation` (None: fixed again).
    pub fn with_animation(mut self, wheel: &ColorWheel, name: &ControlName, animation: Option<Animation>) -> Palette {
        let Some((role, own)) = wheel.color(name) else { return self };
        let color = self.shade(role, own, &vec![]);
        self.colors.entry(role).or_insert(KeptColor { name: name.clone(), color, animation: None }).animation = animation;
        self
    }
}

#[cfg(test)]
mod tests {
    use laterna_source::{Param, ParamKind};

    use laterna_show_types::controls::{Ends, Signal};
    use super::*;

    const RED: Color = [1.0, 0.0, 0.0, 1.0];
    const NAVY: Color = [0.0, 0.0, 0.2, 1.0];

    fn wheel(colors: &[(&str, Color)]) -> ColorWheel {
        let param = |&(name, color): &(&str, Color)| Param { name: name.into(), label: name.into(), kind: ParamKind::Color, default: ParamValue::Color(color) };
        ColorWheel::of(&colors.iter().map(param).collect::<Vec<_>>())
    }

    fn near(colors: &[(ControlName, ParamValue)], want: &[Color]) -> bool {
        colors.len() == want.len() && colors.iter().zip(want).all(|((_, a), b)| (0..4).all(|k| (a.as_color().unwrap()[k] - b[k]).abs() < 1e-9))
    }

    fn between(a: Color, b: Color) -> Animation {
        Animation { signal: Signal::Level(0), ends: Ends::Colors(a, b), soft: false }
    }

    #[test]
    fn every_scene_in_the_same_colours() {
        let from = wheel(&[("colA", RED), ("colBg", NAVY)]);
        let palette = Palette::of(&from, &Animations::new(), None, 1.0).unwrap();
        assert!(near(&palette.applied(&from, &vec![]), &[RED, NAVY]), "the scene it comes from looks the same");
        let other = wheel(&[("shader/colA", [0.0, 0.5, 0.0, 0.7]), ("shader/colB", [0.5, 0.5, 0.0, 1.0]), ("shader/colBg", [0.0, 0.0, 0.0, 1.0])]);
        assert!(near(&palette.applied(&other, &vec![]), &[[1.0, 0.0, 0.0, 0.7], [0.5, 0.0, 0.0, 1.0], NAVY]), "no second colour: the main hue, as bright as it was");
        assert!(Palette::of(&wheel(&[("colB", RED)]), &Animations::new(), None, 1.0).is_none());
    }

    #[test]
    fn what_moves_and_connects_goes_along() {
        let from = wheel(&[("colA", RED), ("colB", [0.0, 1.0, 0.0, 1.0])]);
        let moves = Animations::from([("colA".into(), between(RED, NAVY))]);
        let palette = Palette::of(&from, &moves, Some(Harmony::Monochrome), 0.5).unwrap();
        let moving = palette.moving(|_, name, level| {
            assert_eq!((name.as_str(), level), ("colA", 0.5));
            ParamValue::Color([0.0, 0.0, 0.5, 1.0])
        });
        let other = wheel(&[("colA", [0.4, 0.4, 0.0, 1.0]), ("colB", [0.6, 0.6, 0.0, 1.0])]);
        assert!(near(&palette.applied(&other, &moving), &[[0.0, 0.0, 0.5, 1.0], [0.0, 0.0, 1.0, 1.0]]), "both in the main hue");
    }

    #[test]
    fn changed_in_another_scene() {
        let from = wheel(&[("colA", RED)]);
        let dim = wheel(&[("colA", [0.1, 0.0, 0.0, 1.0]), ("colC", [0.0, 0.0, 0.0, 1.0])]);
        let palette = Palette::of(&from, &Animations::new(), None, 1.0).unwrap();
        let (blue, green) = ([0.0, 0.0, 0.5, 1.0], [0.0, 0.5, 0.0, 1.0]);
        let changed = palette.clone().with_color(&dim, &"colA".into(), blue).with_color(&dim, &"colC".into(), green);
        assert!(near(&changed.applied(&dim, &vec![]), &[blue, green]), "as they were set, however dark the scene's own are");
        assert!(near(&changed.applied(&from, &vec![]), &[blue]), "in the first scene too");
        // connected: the accent turned, the main one goes along
        let turned = palette.clone().with_harmony(Some(Harmony::Monochrome)).with_color(&dim, &"colC".into(), green);
        assert!(near(&turned.applied(&from, &vec![]), &[[0.0, 1.0, 0.0, 1.0]]));
        // moved, then fixed again: as it was
        let moved = palette.clone().with_animation(&dim, &"colA".into(), Some(between(RED, NAVY)));
        assert_eq!(moved.animation(ColorRole::Main), Some(between(RED, NAVY)));
        assert_eq!(moved.with_animation(&dim, &"colA".into(), None), palette);
    }

    #[test]
    fn kept_as_json() {
        let moves = Animations::from([("colA".into(), between(RED, NAVY))]);
        let palette = Palette::of(&wheel(&[("colA", RED), ("colBg", NAVY)]), &moves, Some(Harmony::Triad), 1.0).unwrap();
        let json = serde_json::to_value(&palette).unwrap();
        assert_eq!((&json["harmony"], &json["colors"]["background"]["name"]), (&serde_json::json!("triad"), &serde_json::json!("colBg")));
        assert_eq!(serde_json::from_value::<Palette>(json.clone()).unwrap(), palette);
        let mut unknown = json;
        unknown["colors"]["main"]["animation"] = serde_json::json!({"what": 1});
        assert_eq!(serde_json::from_value::<Palette>(unknown).unwrap().animation(ColorRole::Main), None, "the colours stay");
    }
}
