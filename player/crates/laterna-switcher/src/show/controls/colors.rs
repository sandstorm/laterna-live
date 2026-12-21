//! A scene's colours connected (laterna-core's `color_wheel`): kept, and handed to its running sources.

use laterna_core::show::color_wheel::{ColorWheel, Harmony};
use laterna_source::ParamValue;

use super::controls::Controls;

impl Controls {
    /// How the colours of `id` are connected (None: each on its own).
    pub(super) fn harmony(&self, id: &str) -> Option<Harmony> {
        self.state.read(|state| state.controls(id).harmony())
    }

    /// Connects the colours of `id` from now on (None: each on its own again, as it was set).
    pub fn set_harmony(&self, id: &str, harmony: Option<Harmony>) {
        self.state.change(|state| state.clone().with_controls(id, |controls| controls.with_harmony(harmony)));
        for source in self.sources.running(id) {
            source.set_harmony(harmony);
        }
    }

    /// The colours of `id` as they are set.
    pub(super) fn color_wheel(&self, id: &str) -> ColorWheel {
        let mut wheel = ColorWheel::of(&self.own_params(id));
        for (name, value) in self.state.values(id) {
            wheel.set(&name, &value);
        }
        wheel
    }

    /// When the colour `name` is connected: the main colour (control and value) that gives it the hue of `value`.
    pub(super) fn main_turned_by(&self, id: &str, name: &str, value: &ParamValue) -> Option<(String, ParamValue)> {
        self.color_wheel(id).main_for(self.harmony(id)?, name, value.as_color()?)
    }
}
