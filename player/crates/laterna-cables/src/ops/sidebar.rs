//! Ops.Sidebar.*: the HTML sidebar. Without a DOM the elements are not drawn; their ports carry the values
//! the JavaScript ops set on load.

use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::Registry;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::html::{out_bool_num, out_string};
use std::rc::Rc;

fn set_bool_num(e: &mut Engine, p: PortId, v: bool) {
    e.set_num(p, v as i32 as f64);
}

/// Sets one of the op's own in-ports from inside the op. The engine does not call back into an
/// op that is running, so the caller runs the onChange logic itself when this returns true
/// (port.set only fires onChange when the value changed).
fn set_own_num(e: &mut Engine, p: PortId, v: f64) -> bool {
    let changed = match e.get(p) {
        Value::Num(o) => *o != v || v.is_nan(),
        Value::Bool(o) => (*o as i32 as f64) != v,
        _ => true,
    };
    e.ports[p].value = Value::Num(v);
    changed
}

// Sidebar element references -----------------------------------------------------------------------

/// The `{ parentElement, parentOp }` objects sidebar ops pass down their "childs" ports.
struct SidebarParent;

fn sidebar_ref() -> Value {
    Value::Obj(Rc::new(SidebarParent))
}

/// `parent && parent.parentElement`
fn is_sidebar_parent(v: &Value) -> bool {
    match v {
        Value::Obj(o) => o.is::<SidebarParent>(),
        _ => false,
    }
}

/// The onParentChanged of the sidebar items: siblings.set(null), then siblings.set(parent) when
/// the parent carries a sidebar element.
fn pass_sidebar_parent(e: &mut Engine, link: PortId, siblings: PortId) {
    e.set(siblings, Value::None);
    let parent = e.get(link).clone();
    if is_sidebar_parent(&parent) {
        e.set(siblings, parent);
    }
}

// Ops.Sidebar.Sidebar ------------------------------------------------------------------------------

struct Sidebar {
    visible: PortId,
    default_minimized: PortId,
    is_open: PortId,
    /// sidebarEl has the class sidebar--closed
    closed: bool,
}

pub fn sidebar(b: &mut Builder) -> Box<dyn Op> {
    let visible = b.in_bool("Visible", true);
    b.in_float("Opacity", 1.0);
    let default_minimized = b.in_bool("Default Minimized", false);
    b.in_float("Minimized Opacity", 0.5);
    b.in_bool("Show undo button", false);
    b.in_bool("Show Minimize", false);
    b.in_string("Title", "");
    b.in_bool("Side", false);
    b.in_bool("Default CSS", true);
    let children = b.out_object("childs");
    let is_open = out_bool_num(b, "Opfened", false);
    b.e.set(children, sidebar_ref());
    let mut op = Sidebar { visible, default_minimized, is_open, closed: false };
    op.on_default_minimized(b.e);
    Box::new(op)
}

impl Sidebar {
    fn on_default_minimized(&mut self, e: &mut Engine) {
        self.closed = e.bool(self.default_minimized);
        if e.bool(self.visible) {
            set_bool_num(e, self.is_open, !self.closed);
        }
    }
}

impl Op for Sidebar {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.default_minimized {
            self.on_default_minimized(e);
        } else if p == self.visible {
            if e.bool(self.visible) {
                if !self.closed {
                    set_bool_num(e, self.is_open, true);
                }
            } else {
                set_bool_num(e, self.is_open, false);
            }
        }
    }
}

// Ops.Sidebar.Group --------------------------------------------------------------------------------

struct Group {
    link: PortId,
    next: PortId,
    children: PortId,
}

pub fn group(b: &mut Builder) -> Box<dyn Op> {
    let link = b.in_object("link");
    b.in_string("Text", "Group");
    b.in_bool("Show Title", true);
    b.in_bool("Default Minimized", false);
    b.in_bool("Visible", true);
    Box::new(Group { link, next: b.out_object("next"), children: b.out_object("childs") })
}

impl Op for Group {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.link {
            e.set(self.children, Value::None);
            let parent = e.get(self.link).clone();
            if is_sidebar_parent(&parent) {
                e.set(self.children, sidebar_ref());
                e.set(self.next, parent);
            }
        }
    }
}

// Ops.Sidebar.Button_v2 / SidebarText_v3 / SideBarStyle ---------------------------------------------

/// Sidebar items whose only port logic is handing the parent on to their "childs".
struct SidebarItem {
    link: PortId,
    siblings: PortId,
}

impl Op for SidebarItem {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.link {
            pass_sidebar_parent(e, self.link, self.siblings);
        }
    }
}

pub fn button_v2(b: &mut Builder) -> Box<dyn Op> {
    let link = b.in_object("link");
    b.in_string("Text", "Button");
    let siblings = b.out_object("childs");
    b.out_trigger("Pressed Trigger"); // fires on clicks only
    b.in_bool("Grey Out", false);
    b.in_bool("Visible", true);
    Box::new(SidebarItem { link, siblings })
}

pub fn sidebar_text_v3(b: &mut Builder) -> Box<dyn Op> {
    let link = b.in_object("link");
    b.in_string("Text", "Value");
    b.in_string("Id", "");
    let siblings = b.out_object("childs");
    b.in_bool("Visible", true);
    Box::new(SidebarItem { link, siblings })
}

pub fn sidebar_style(b: &mut Builder) -> Box<dyn Op> {
    let link = b.in_object("link");
    b.in_float("Width", 220.0);
    b.in_float("Round Corners", 10.0);
    b.in_string("Special Color", "#07f78c");
    Box::new(SidebarItem { link, siblings: b.out_object("childs") })
}

// Ops.Sidebar.Slider_v3 ----------------------------------------------------------------------------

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

// Ops.Sidebar.Toggle_v4 ----------------------------------------------------------------------------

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

// Ops.Sidebar.SideBarSwitch ------------------------------------------------------------------------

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

/// Ops.Sidebar.Slider (v1): Result follows Input (clamped to Min..Max) and Default; on load it is Default.
/// No sidebar UI (no pointer input in renders).
pub fn sidebar_slider_v1(b: &mut Builder) -> Box<dyn Op> {
    let ports = [
        O("link"), S("Text", "Slider"), F("Min", 0.0), F("Max", 1.0), F("Step", 0.00001), B("Grey Out", false), B("Visible", true),
        F("Input", 0.5), T("Set Default"), T("Reset"), F("Default", 0.5), OO("childs"), ON("Result", 0.5),
    ];
    func(b, &ports, false, |c, ev| {
        match ev {
            Ev::Change(7) => {
                let (lo, hi) = (c.n(2), c.n(3));
                let mut v = c.n(7);
                if v > hi {
                    v = hi;
                } else if v < lo {
                    v = lo;
                }
                c.set(12, v);
            }
            Ev::Change(10) => {
                let d = c.n(10);
                c.set(12, d);
            }
            Ev::Loaded | Ev::Trigger(9) => {
                let d = c.n(10);
                c.set(12, d);
                c.set(7, d);
            }
            Ev::Trigger(8) => {
                // Set Default: the input becomes the default
                let (lo, hi) = (c.n(2), c.n(3));
                let v = c.n(7).clamp(lo.min(hi), hi.max(lo));
                c.set(12, v);
                c.set(10, v);
            }
            _ => {}
        }
    })
}

/// Ops.Sidebar.Toggle_v3: Value follows Input (Toggled fires on every change); no sidebar UI
pub fn sidebar_toggle_v3(b: &mut Builder) -> Box<dyn Op> {
    let ports = [O("link"), S("Text", "Toggle"), B("Input", true), T("Set Default"), B("Default", true), B("Grey Out", false), B("Visible", true), OO("childs"), ON("Value", 1.0), OT("Toggled")];
    func(b, &ports, false, |c, ev| match ev {
        Ev::Change(2) => {
            let v = c.b(2);
            c.set_bool(8, v);
            c.trig(9);
        }
        Ev::Trigger(3) => {
            let v = c.b(2);
            c.set_bool(4, v);
            c.set_bool(8, v);
            c.trig(9);
        }
        _ => {}
    })
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Sidebar.Button_v2", button_v2);
    r.insert("Ops.Sidebar.Group", group);
    r.insert("Ops.Sidebar.Sidebar", sidebar);
    r.insert("Ops.Sidebar.SideBarStyle", sidebar_style);
    r.insert("Ops.Sidebar.SideBarSwitch", sidebar_switch);
    r.insert("Ops.Sidebar.SidebarText_v3", sidebar_text_v3);
    r.insert("Ops.Sidebar.Slider_v3", slider_v3);
    r.insert("Ops.Sidebar.Slider", sidebar_slider_v1);
    r.insert("Ops.Sidebar.Toggle_v3", sidebar_toggle_v3);
    r.insert("Ops.Sidebar.Toggle_v4", toggle_v4);
}
