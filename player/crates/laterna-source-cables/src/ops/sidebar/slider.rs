//! Ops.Sidebar.Slider_v3

use crate::engine::{Builder, Engine, Op, PortId, Value};
use super::set_ports::set_own_num;
use super::sidebar_parent::pass_sidebar_parent;

struct SliderV3 {
    link: PortId,
    min: PortId,
    max: PortId,
    input: PortId,
    set_default: PortId,
    reset: PortId,
    default_value: PortId,
    siblings: PortId,
    result: PortId,
}

pub fn slider_v3(b: &mut Builder) -> Box<dyn Op> {
    let link = b.in_object("link");
    b.in_string("Text", "Slider");
    let min = b.in_float("Min", 0.0);
    let max = b.in_float("Max", 1.0);
    b.in_float("Step", 0.00001);
    b.in_string("Suffix", "");
    b.in_bool("Grey Out", false);
    b.in_bool("Visible", true);
    let input = b.in_float("Input", 0.5);
    let set_default = b.in_trigger("Set Default");
    let reset = b.in_trigger("Reset");
    let default_value = b.in_float("Default", 0.5);
    b.hide(default_value);
    let siblings = b.out_object("childs");
    let result = b.out_number("Result");
    b.e.ports[result].value = Value::Num(0.5); // outNumber("Result", defaultValuePort.get())
    Box::new(SliderV3 { link, min, max, input, set_default, reset, default_value, siblings, result })
}

impl SliderV3 {
    fn clamp(&self, e: &Engine, v: f64) -> f64 {
        let (min, max) = (e.num(self.min), e.num(self.max));
        if v > max {
            max
        } else if v < min {
            min
        } else {
            v
        }
    }
    fn on_input_changed(&mut self, e: &mut Engine) {
        let v = self.clamp(e, e.num(self.input));
        e.set_num(self.result, v);
    }
    /// inputValuePort.set(v) from inside the op
    fn set_input(&mut self, e: &mut Engine, v: f64) {
        if set_own_num(e, self.input, v) {
            self.on_input_changed(e);
        }
    }
}

impl Op for SliderV3 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.link {
            pass_sidebar_parent(e, self.link, self.siblings);
        } else if p == self.input {
            self.on_input_changed(e);
        } else if p == self.default_value {
            let v = e.num(self.default_value);
            e.set_num(self.result, v);
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.set_default {
            let v = self.clamp(e, e.num(self.input));
            e.set_num(self.result, v);
            if set_own_num(e, self.default_value, v) {
                e.set_num(self.result, v); // onDefaultValueChanged
            }
        } else if p == self.reset {
            let v = e.num(self.default_value);
            e.set_num(self.result, v);
            self.set_input(e, v);
        }
    }
    fn patch_loaded(&mut self, e: &mut Engine) {
        // op.onLoaded; patch.config.sidebar is not set
        let v = e.num(self.default_value);
        e.set_num(self.result, v);
        self.set_input(e, v);
    }
}
