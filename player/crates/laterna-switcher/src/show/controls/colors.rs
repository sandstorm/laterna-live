//! A scene's colours connected (laterna-core's `color_wheel`): kept, and handed to its running sources. Its colours as the
//! `Palette` an ME keeps, and that palette changed with the scene's controls.

use laterna_core::show::ids::ControlName;
use laterna_core::api::command::SceneCommand;
use laterna_core::show::color_wheel::{ColorRole, ColorWheel, Harmony};
use laterna_core::show::ids::SceneId;
use laterna_core::show::palette::Palette;
use laterna_core::show::state::SceneControls;
use laterna_source::ParamValue;

use crate::source::AUDIO;
use super::controls::Controls;

impl Controls {
    /// How the colours of `scene` are connected (None: each on its own).
    pub(super) fn harmony(&self, scene: &SceneId) -> Option<Harmony> {
        self.state.read(|state| state.controls(scene).harmony())
    }

    /// Connects the colours of `scene` from now on (None: each on its own again, as it was set).
    pub fn set_harmony(&self, scene: &SceneId, harmony: Option<Harmony>) {
        self.state.change(|state| state.clone().with_controls(scene, |controls| controls.with_harmony(harmony)));
        for source in self.sources.running(scene) {
            source.set_harmony(harmony);
        }
    }

    /// The colours of `scene` as they are set.
    pub(super) fn color_wheel(&self, scene: &SceneId) -> ColorWheel {
        let mut wheel = ColorWheel::of(&self.own_params(scene));
        for (name, value) in self.state.values(scene) {
            wheel.set(&name, &value);
        }
        wheel
    }

    /// When the colour `name` is connected: the main colour (control and value) that gives it the hue of `value`.
    pub(super) fn main_turned_by(&self, scene: &SceneId, name: &ControlName, value: &ParamValue) -> Option<(ControlName, ParamValue)> {
        self.color_wheel(scene).main_for(self.harmony(scene)?, name, value.as_color()?)
    }

    /// The colours of `scene` as a palette for an ME to keep (None: it has no main colour).
    pub fn palette_of(&self, scene: &SceneId) -> Option<Palette> {
        let level = self.state.values(scene).get(AUDIO).and_then(|value| value.as_f64()).unwrap_or(1.0);
        Palette::of(&self.color_wheel(scene), &self.animations_of(scene).iter().cloned().collect(), self.harmony(scene), level)
    }

    /// The palette `kept` after `command` to `scene`, when that is about its colours (None: it is not; then it
    /// changes the scene).
    pub fn palette_after(&self, kept: &Palette, scene: &SceneId, command: &SceneCommand) -> Option<Palette> {
        let wheel = self.color_wheel(scene);
        let kept = kept.clone();
        // as the palette shows it, without what moves it
        let shown = |name: &ControlName| kept.applied(&wheel, &vec![]).into_iter().find(|(own, _)| own == name).map(|(_, value)| value);
        match command {
            SceneCommand::SetHarmony { harmony } => Some(kept.with_harmony(*harmony)),
            SceneCommand::SetValue { name, value } => {
                shown(name)?;
                Some(kept.with_color(&wheel, name, value.as_color()?))
            }
            SceneCommand::Hue { name, pos } => {
                let moved = self.hue_moved(scene, name, shown(name)?.as_color()?, *pos);
                Some(kept.with_color(&wheel, name, moved.as_color()?))
            }
            SceneCommand::SetAnimation { name, animation } => {
                shown(name)?;
                if animation.is_some_and(|animation| !matches!(animation.ends, laterna_core::show::state::Ends::Colors(..))) {
                    log::warn!("{} {}: a colour cannot follow numbers", scene, name);
                    return Some(kept);
                }
                Some(kept.with_animation(&wheel, name, *animation))
            }
            SceneCommand::CycleAnimation { name } => {
                let value = shown(name)?;
                let next = self.next_animation(scene, name, kept.animation(ColorRole::of(name)?), Some(value))?;
                Some(kept.with_animation(&wheel, name, next))
            }
            _ => None,
        }
    }

    /// The controls of `scene` as a surface shows them on an ME that keeps `palette`: the palette's harmony, and what moves its
    /// colours.
    pub fn controls_in(&self, palette: &Palette, scene: &SceneId) -> SceneControls {
        let controls = self.state.read(|state| state.controls(scene).clone());
        let mut animations = controls.animations().clone();
        for (name, _) in self.color_wheel(scene).values() {
            animations.remove(&name);
            if let Some(animation) = ColorRole::of(&name).and_then(|role| palette.animation(role)) {
                animations.insert(name, animation);
            }
        }
        controls.with_animations(animations).with_harmony(palette.harmony())
    }
}
