//! `Palette`: the colours an ME keeps from scene to scene ("keep colours"), taken from the scene on program when it was
//! switched on.
//!
//! Every scene the ME shows takes hue and strength from the palette, by what its colours are for (`ColorRole`), and
//! keeps its own brightness: a dark background stays dark. What moves the palette's colours (the beat, the sound) and
//! how they are connected goes along. The scenes' own colours stay stored as they are.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use laterna_source::ParamValue;

use super::color_wheel::{in_hue, Color, ColorRole, ColorWheel, Harmony};
use super::hue::{hsv, rgb};
use super::state::{Animation, Animations};

/// Darker than this a colour has no hue to give.
const BLACK: f64 = 0.02;

/// What moves a kept colour.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
struct KeptAnimation {
    animation: Animation,
    /// how bright the colour was set in the scene it was made for
    brightness: f64,
}

/// One colour of a palette.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
struct KeptColor {
    /// the control it comes from (random colours are drawn by its name: the same ones as there)
    name: String,
    color: Color,
    /// how bright the scene it was set in has this colour itself: `color` is brighter or darker than that by as much as
    /// every other scene's will be
    brightness: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    animation: Option<KeptAnimation>,
}

/// The colours an ME keeps. In state.json: `{"colors": {"main": {"name", "color", "brightness", "animation"}, …},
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
            let brightness = hsv(color).2;
            let animation = animations.get(name).map(|animation| KeptAnimation { animation: *animation, brightness });
            colors.entry(role).or_insert(KeptColor { name: name.to_string(), color, brightness, animation });
        }
        colors.contains_key(&ColorRole::Main).then_some(Palette { colors, harmony, level })
    }

    pub fn harmony(&self) -> Option<Harmony> {
        self.harmony
    }

    pub fn with_harmony(self, harmony: Option<Harmony>) -> Palette {
        Palette { harmony, ..self }
    }

    /// The colours that move, now: `value(animation, name, level)` is what an animation makes of the colour `name`.
    pub fn moving(&self, value: impl Fn(&Animation, &str, f64) -> ParamValue) -> Moving {
        let now = |(role, kept): (&ColorRole, &KeptColor)| Some((*role, value(&kept.animation.as_ref()?.animation, &kept.name, self.level).as_color()?));
        self.colors.iter().filter_map(now).collect()
    }

    /// What moves the colour for `role`.
    pub fn animation(&self, role: ColorRole) -> Option<Animation> {
        Some(self.colors.get(&role)?.animation.as_ref()?.animation)
    }

    /// The colours of the scene `wheel` in this palette, every one of them. `moving`: the palette's own that move, as they
    /// are now.
    pub fn applied(&self, wheel: &ColorWheel, moving: &Moving) -> Vec<(String, ParamValue)> {
        wheel.colors().map(|(name, role, own)| (name.to_string(), ParamValue::Color(self.shade(role, own, moving)))).collect()
    }

    /// The colour `own` of a scene, for `role`, in this palette.
    fn shade(&self, role: ColorRole, own: Color, moving: &Moving) -> Color {
        // a role the palette lacks: the nearest one; a background is never lit by a foreground's colour
        let instead: &[ColorRole] = match role {
            ColorRole::Main | ColorRole::Background => &[],
            ColorRole::Second => &[ColorRole::Main],
            ColorRole::Accent => &[ColorRole::Second, ColorRole::Main],
        };
        let Some((color, brightness)) = std::iter::once(&role).chain(instead).find_map(|role| self.now(*role, moving)) else { return own };
        let color = match (self.harmony, self.now(ColorRole::Main, moving)) {
            (Some(harmony), Some((main, _))) if role != ColorRole::Main => in_hue(color, hsv(main).0 + harmony.turn(role)),
            _ => color,
        };
        let (hue, strong, bright) = hsv(color);
        if brightness < BLACK {
            // it was black where it comes from: black gives nothing, but what was made of it since does
            return if bright < BLACK { own } else { [color[0], color[1], color[2], own[3]] };
        }
        let [r, g, b] = rgb(hue, strong, (hsv(own).2 * bright / brightness).min(1.0));
        [r, g, b, own[3]]
    }

    /// The colour for `role` as it is now, and the brightness it is measured by.
    fn now(&self, role: ColorRole, moving: &Moving) -> Option<(Color, f64)> {
        let kept = self.colors.get(&role)?;
        let moved = moving.iter().find(|(moved, _)| *moved == role).map(|(_, color)| *color);
        Some(match (&kept.animation, moved) {
            (Some(animation), Some(color)) => (color, animation.brightness),
            _ => (kept.color, kept.brightness),
        })
    }

    /// With the colour `name` of the scene `wheel` set to `color` (connected: the main one turns so that it gets that hue).
    pub fn with_color(mut self, wheel: &ColorWheel, name: &str, color: Color) -> Palette {
        let Some((role, own)) = wheel.color(name) else { return self };
        if let (Some(harmony), Some(main)) = (self.harmony, self.colors.get_mut(&ColorRole::Main)) {
            let (hue, strong, bright) = hsv(color);
            if role != ColorRole::Main && strong >= BLACK && bright >= BLACK {
                main.color = in_hue(main.color, hue - harmony.turn(role));
            }
        }
        let animation = self.colors.remove(&role).and_then(|kept| kept.animation);
        self.colors.insert(role, KeptColor { name: name.to_string(), color, brightness: hsv(own).2, animation });
        self
    }

    /// With the colour `name` of the scene `wheel` moved by `animation` (None: fixed again).
    pub fn with_animation(mut self, wheel: &ColorWheel, name: &str, animation: Option<Animation>) -> Palette {
        let Some((role, own)) = wheel.color(name) else { return self };
        let brightness = hsv(own).2;
        let color = self.shade(role, own, &vec![]);
        let kept = self.colors.entry(role).or_insert(KeptColor { name: name.to_string(), color, brightness, animation: None });
        kept.animation = animation.map(|animation| KeptAnimation { animation, brightness });
        self
    }
}

#[cfg(test)]
mod tests {
    use laterna_source::{Param, ParamKind};

    use crate::show::state::{Ends, Signal};
    use super::*;

    const RED: Color = [1.0, 0.0, 0.0, 1.0];
    const NAVY: Color = [0.0, 0.0, 0.2, 1.0];

    fn wheel(colors: &[(&str, Color)]) -> ColorWheel {
        let param = |&(name, color): &(&str, Color)| Param { name: name.into(), label: name.into(), kind: ParamKind::Color, default: ParamValue::Color(color) };
        ColorWheel::of(&colors.iter().map(param).collect::<Vec<_>>())
    }

    fn near(colors: &[(String, ParamValue)], want: &[Color]) -> bool {
        colors.len() == want.len() && colors.iter().zip(want).all(|((_, a), b)| (0..4).all(|k| (a.as_color().unwrap()[k] - b[k]).abs() < 1e-9))
    }

    fn between(a: Color, b: Color) -> Animation {
        Animation { signal: Signal::Level(0), ends: Ends::Colors(a, b), soft: false }
    }

    #[test]
    fn hue_and_strength_of_the_palette_brightness_of_the_scene() {
        let from = wheel(&[("colA", RED), ("colBg", NAVY)]);
        let palette = Palette::of(&from, &Animations::new(), None, 1.0).unwrap();
        assert!(near(&palette.applied(&from, &vec![]), &[RED, NAVY]), "the scene it comes from looks the same");
        let other = wheel(&[("shader/colA", [0.0, 0.5, 0.0, 0.7]), ("shader/colB", [1.0, 1.0, 0.0, 1.0]), ("shader/colBg", [0.1, 0.1, 0.1, 1.0])]);
        assert!(near(&palette.applied(&other, &vec![]), &[[0.5, 0.0, 0.0, 0.7], RED, [0.0, 0.0, 0.1, 1.0]]), "no second colour: the main one");
        assert!(Palette::of(&wheel(&[("colB", RED)]), &Animations::new(), None, 1.0).is_none());
        // black gives no hue; white stays white
        let black = Palette::of(&wheel(&[("colA", [1.0; 4]), ("colBg", [0.0, 0.0, 0.0, 1.0])]), &Animations::new(), None, 1.0).unwrap();
        assert!(near(&black.applied(&from, &vec![]), &[[1.0; 4], NAVY]));
    }

    #[test]
    fn what_moves_and_connects_goes_along() {
        let from = wheel(&[("colA", RED), ("colB", [0.0, 1.0, 0.0, 1.0])]);
        let moves = Animations::from([("colA".to_string(), between(RED, NAVY))]);
        let palette = Palette::of(&from, &moves, Some(Harmony::Monochrome), 0.5).unwrap();
        let moving = palette.moving(|_, name, level| {
            assert_eq!((name, level), ("colA", 0.5));
            ParamValue::Color([0.0, 0.0, 0.5, 1.0])
        });
        let dim = wheel(&[("colA", [0.4, 0.4, 0.0, 1.0]), ("colB", [0.6, 0.6, 0.0, 1.0])]);
        assert!(near(&palette.applied(&dim, &moving), &[[0.0, 0.0, 0.2, 1.0], [0.0, 0.0, 0.6, 1.0]]), "half as bright as set, both in the main hue");
    }

    #[test]
    fn changed_in_another_scene() {
        let from = wheel(&[("colA", RED)]);
        let dim = wheel(&[("colA", [0.5, 0.0, 0.0, 1.0]), ("colC", [0.5; 4])]);
        let palette = Palette::of(&from, &Animations::new(), None, 1.0).unwrap();
        let blue = palette.clone().with_color(&dim, "colA", [0.0, 0.0, 0.5, 1.0]);
        assert!(near(&blue.applied(&dim, &vec![])[..1], &[[0.0, 0.0, 0.5, 1.0]]), "as it was set there");
        assert!(near(&blue.applied(&from, &vec![]), &[[0.0, 0.0, 1.0, 1.0]]), "the first scene as bright as it was");
        // a colour the palette did not have
        let accent = palette.clone().with_color(&dim, "colC", [0.0, 0.5, 0.0, 1.0]);
        assert!(near(&accent.applied(&dim, &vec![]), &[[0.5, 0.0, 0.0, 1.0], [0.0, 0.5, 0.0, 0.5]]));
        // connected: the accent turned, the main one goes along
        let opposite = palette.clone().with_harmony(Some(Harmony::Monochrome)).with_color(&dim, "colC", [0.0, 0.5, 0.0, 0.5]);
        assert!(near(&opposite.applied(&from, &vec![]), &[[0.0, 1.0, 0.0, 1.0]]));
        // moved, then fixed again: as it was
        let moved = palette.clone().with_animation(&dim, "colA", Some(between(RED, NAVY)));
        assert_eq!(moved.animation(ColorRole::Main), Some(between(RED, NAVY)));
        assert_eq!(moved.with_animation(&dim, "colA", None), palette);
    }

    #[test]
    fn kept_as_json() {
        let moves = Animations::from([("colA".to_string(), between(RED, NAVY))]);
        let palette = Palette::of(&wheel(&[("colA", RED), ("colBg", NAVY)]), &moves, Some(Harmony::Triad), 1.0).unwrap();
        let json = serde_json::to_value(&palette).unwrap();
        assert_eq!((&json["harmony"], &json["colors"]["background"]["name"]), (&serde_json::json!("triad"), &serde_json::json!("colBg")));
        assert_eq!(serde_json::from_value::<Palette>(json).unwrap(), palette);
    }
}
