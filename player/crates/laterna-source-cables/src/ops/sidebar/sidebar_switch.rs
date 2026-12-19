//! Ops.Sidebar.SideBarSwitch

use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::html::out_string;
use super::sidebar_parent::pass_sidebar_parent;

struct SideBarSwitch {
    link: PortId,
    names: PortId,
    style: PortId,
    input: PortId,
    set_default: PortId,
    default_value: PortId,
    siblings: PortId,
    index: PortId,
    string: PortId,
    tabs: Vec<String>,
}

pub fn sidebar_switch(b: &mut Builder) -> Box<dyn Op> {
    let link = b.in_object("link");
    let names = b.in_array("Names");
    let style = b.in_string("Style", "Switch");
    b.in_string("Text", "Switch");
    let input = b.in_float("Input", 0.0);
    let set_default = b.in_trigger("Set Default");
    b.in_bool("Grey Out", false);
    let default_value = b.in_float("Default", 0.0);
    let siblings = b.out_object("childs");
    let index = b.out_number("Index");
    b.e.ports[index].value = Value::Num(-1.0);
    let string = out_string(b, "String");
    Box::new(SideBarSwitch { link, names, style, input, set_default, default_value, siblings, index, string, tabs: vec![] })
}

impl SideBarSwitch {
    fn rebuild(&mut self, e: &mut Engine) {
        self.tabs.clear();
        let Value::Arr(arr) = e.get(self.names).clone() else { return };
        let default = e.num(self.default_value);
        for (i, v) in arr.iter().enumerate() {
            self.tabs.push(Value::Num(*v).as_str()); // String(arr[i])
            if i as f64 == default {
                self.set_active(e, i);
            }
        }
    }
    fn set_active(&mut self, e: &mut Engine, i: usize) {
        e.set_num(self.index, i as f64);
        e.set(self.string, Value::Str(self.tabs[i].as_str().into()));
    }
}

impl Op for SideBarSwitch {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.link {
            pass_sidebar_parent(e, self.link, self.siblings);
        } else if p == self.names || p == self.style {
            self.rebuild(e);
        } else if p == self.input {
            // tabEles[inInput.get()] exists only for integer indices
            let i = e.num(self.input);
            if i >= 0.0 && i.fract() == 0.0 && (i as usize) < self.tabs.len() {
                self.set_active(e, i as usize);
            }
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.set_default {
            let v = e.num(self.index);
            e.ports[self.default_value].value = Value::Num(v); // Default has no onChange
        }
    }
}
