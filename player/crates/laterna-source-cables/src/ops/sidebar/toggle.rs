//! Ops.Sidebar.Toggle_v4

use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::html::out_bool_num;
use super::set_ports::{set_bool_num, set_own_num};
use super::sidebar_parent::pass_sidebar_parent;

struct ToggleV4 {
    link: PortId,
    input: PortId,
    store_default: PortId,
    default_value: PortId,
    siblings: PortId,
    value: PortId,
    toggled: PortId,
}

pub fn toggle_v4(b: &mut Builder) -> Box<dyn Op> {
    let link = b.in_object("link");
    b.in_string("Text", "Toggle");
    let input = b.in_bool("Input", true);
    let store_default = b.in_trigger("Set Default");
    let default_value = b.in_bool("Default", false);
    b.in_bool("Grey Out", false);
    b.in_bool("Visible", true);
    let siblings = b.out_object("childs");
    let value = out_bool_num(b, "Value", false);
    let toggled = b.out_trigger("Toggled");
    b.hide(default_value);
    Box::new(ToggleV4 { link, input, store_default, default_value, siblings, value, toggled })
}

impl ToggleV4 {
    fn on_input_changed(&mut self, e: &mut Engine) {
        let v = e.bool(self.input);
        set_bool_num(e, self.value, v);
        e.trigger(self.toggled);
    }
}

impl Op for ToggleV4 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.link {
            pass_sidebar_parent(e, self.link, self.siblings);
        } else if p == self.input {
            self.on_input_changed(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.store_default {
            let v = e.get(self.input).clone();
            e.ports[self.default_value].value = v.clone(); // Default has no onChange
            set_bool_num(e, self.value, v.truthy());
            e.trigger(self.toggled);
        }
    }
    fn init(&mut self, e: &mut Engine) {
        // op.init = reset
        let d = e.get(self.default_value).clone();
        set_bool_num(e, self.value, d.truthy());
        if set_own_num(e, self.input, d.num()) {
            self.on_input_changed(e);
        }
        e.trigger(self.toggled);
    }
}
