//! Input / UI ops: mouse, keyboard, touch, the HTML sidebar, fullscreen, performance meter.
//! The native player has no DOM and no pointer or keyboard events, so these ops produce what the
//! JavaScript ops produce in a page nobody interacts with: their initial values, the values the
//! port logic derives on load, and pass-through triggers. Canvas size is cgl.width/height with a
//! pixel density of 1 (the reference page runs at devicePixelRatio 1; body = canvas size).

use crate::engine::{Builder, Engine, Kind, Op, PortId, Value};
use std::rc::Rc;

/// op.outString(name): a string out port, initially ""
fn out_string(b: &mut Builder, name: &str) -> PortId {
    let p = b.out_number(name);
    b.e.ports[p].kind = Kind::String;
    b.e.ports[p].value = Value::Str("".into());
    p
}

/// op.outBoolNum(name, v): booleans stored as 0/1
fn out_bool_num(b: &mut Builder, name: &str, v: bool) -> PortId {
    let p = b.out_number(name);
    b.e.ports[p].value = Value::Num(v as i32 as f64);
    p
}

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

/// JavaScript Math.round
fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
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

// Ops.Devices.Mouse.Mouse_v2 -----------------------------------------------------------------------

struct MouseV2 {
    normalize: PortId,
    smooth: PortId,
    smooth_speed: PortId,
    multiply: PortId,
    x: PortId,
    y: PortId,
    mouse: (f64, f64),
    line: (f64, f64),
    /// setInterval(updateSmooth, 5): start time (s) and ticks run so far
    smooth_timer: Option<(f64, u64)>,
}

pub fn mouse_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_bool("Active", true);
    b.in_bool("relative", false);
    let normalize = b.in_bool("normalize", false);
    b.in_bool("flip y", true);
    b.in_string("Area", "Canvas");
    b.in_bool("right click prevent default", true);
    b.in_bool("Touch support", true);
    let smooth = b.in_bool("smooth", false);
    let smooth_speed = b.in_float("smoothSpeed", 20.0);
    let multiply = b.in_float("multiply", 1.0);
    let x = b.out_number("x");
    let y = b.out_number("y");
    out_bool_num(b, "button down", false);
    b.out_trigger("click");
    b.out_trigger("Button Up");
    b.out_trigger("click right");
    out_bool_num(b, "mouseOver", false);
    b.out_number("button");
    // mouseX/Y start at the canvas centre (in canvas pixels) and are output unscaled
    let mouse = (b.e.cgl.width as f64 / 2.0, b.e.cgl.height as f64 / 2.0);
    b.e.set_num(x, mouse.0);
    b.e.set_num(y, mouse.1);
    b.anim_frame();
    Box::new(MouseV2 { normalize, smooth, smooth_speed, multiply, x, y, mouse, line: mouse, smooth_timer: None })
}

impl MouseV2 {
    fn set_value(&self, e: &mut Engine, x: f64, y: f64) {
        let or0 = |v: f64| if v.is_nan() { 0.0 } else { v };
        let m = e.num(self.multiply);
        if e.bool(self.normalize) {
            let (w, h) = (e.cgl.width as f64, e.cgl.height as f64);
            e.set_num(self.x, (or0(x) / w * 2.0 - 1.0) * m);
            e.set_num(self.y, (or0(y) / h * 2.0 - 1.0) * m);
        } else {
            e.set_num(self.x, or0(x) * m);
            e.set_num(self.y, or0(y) * m);
        }
    }

    fn update_smooth(&mut self, e: &mut Engine) {
        let mut speed = e.num(self.smooth_speed);
        if speed <= 0.0 {
            speed = 0.01;
        }
        let step = |line: f64, target: f64| {
            let s = js_round((target - line).abs() / speed);
            if line < target { line + s } else { line - s }
        };
        self.line = (step(self.line.0, self.mouse.0), step(self.line.1, self.mouse.1));
        self.set_value(e, self.line.0, self.line.1);
    }
}

impl Op for MouseV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.normalize {
            self.mouse = (0.0, 0.0);
            self.set_value(e, 0.0, 0.0);
        } else if p == self.smooth {
            self.smooth_timer = if e.bool(self.smooth) { Some((e.now, 0)) } else { None };
        }
    }
    fn anim_frame(&mut self, e: &mut Engine, _t: f64) {
        // The JS interval runs every 5 ms of wall-clock time; here it catches up on the patch clock.
        let Some((start, done)) = self.smooth_timer else { return };
        let due = (((e.now - start) / 0.005).floor().max(0.0) as u64).min(done + 1000);
        for _ in done..due {
            self.update_smooth(e);
        }
        self.smooth_timer = Some((start, due));
    }
}

// Ops.Devices.Mouse.Mouse_v4 -----------------------------------------------------------------------

struct MouseV4 {
    coords: PortId,
    x: PortId,
    y: PortId,
    /// 0 pixel, 1 -1 to 1, 2 0 to 1, 3 pixel display
    normalize: u8,
}

pub fn mouse_v4(b: &mut Builder) -> Box<dyn Op> {
    let coords = b.in_string("Coordinates", "-1 to 1");
    b.in_string("Area", "Canvas Area");
    b.in_bool("flip y", true);
    b.in_bool("right click prevent default", true);
    b.in_string("Events", "Pointer");
    b.in_bool("Passive Events", false);
    b.in_object("Element");
    b.in_bool("Active", true);
    let x = b.out_number("x");
    let y = b.out_number("y");
    b.out_trigger("click");
    b.out_trigger("click right");
    out_bool_num(b, "Button is down", false);
    out_bool_num(b, "Mouse is hovering", false);
    b.out_number("Movement X");
    b.out_number("Movement Y");
    b.out_object("Event");
    Box::new(MouseV4 { coords, x, y, normalize: 1 })
}

// Ops.Devices.Mouse.Mouse_v3: same headless behaviour as v4 (onStart on loadedValueSet), fewer ports
pub fn mouse_v3(b: &mut Builder) -> Box<dyn Op> {
    let coords = b.in_string("Coordinates", "-1 to 1");
    b.in_string("Area", "Canvas");
    b.in_bool("flip y", true);
    b.in_bool("right click prevent default", true);
    b.in_bool("Touch support", true);
    b.in_bool("Passive Events", false);
    b.in_bool("Active", true);
    let x = b.out_number("x");
    let y = b.out_number("y");
    b.out_trigger("click");
    b.out_trigger("click right");
    out_bool_num(b, "Button is down", false);
    out_bool_num(b, "Mouse is hovering", false);
    b.out_number("Movement X");
    b.out_number("Movement Y");
    Box::new(MouseV4 { coords, x, y, normalize: 1 })
}

impl Op for MouseV4 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.coords {
            // updateCoordNormalizing: unknown values keep the previous mode
            match e.get(self.coords).as_str().as_str() {
                "Pixel" => self.normalize = 0,
                "-1 to 1" => self.normalize = 1,
                "0 to 1" => self.normalize = 2,
                "Pixel Display" => self.normalize = 3,
                _ => {}
            }
        }
    }
    fn values_set(&mut self, e: &mut Engine) {
        // onStart: the area element (canvas, its parent or the body) is canvas-sized here
        let (w, h) = (e.cgl.width as f64, e.cgl.height as f64);
        let (x, y) = match self.normalize {
            0 | 3 => (w / 2.0, h / 2.0),
            1 => (0.0, 0.0),
            _ => (0.5, 0.5),
        };
        e.set_num(self.x, x);
        e.set_num(self.y, y);
    }
}

// Ops.Devices.Mouse.MouseButtons -------------------------------------------------------------------

struct NoLogic;
impl Op for NoLogic {}

pub fn mouse_buttons(b: &mut Builder) -> Box<dyn Op> {
    b.out_trigger("Click Left");
    b.out_trigger("Click Right");
    b.out_trigger("Double Click");
    out_bool_num(b, "Button pressed Left", false);
    out_bool_num(b, "Button pressed Middle", false);
    out_bool_num(b, "Button pressed Right", false);
    for side in ["Left", "Middle", "Right"] {
        b.out_trigger(&format!("Mouse Down {}", side));
    }
    for side in ["Left", "Middle", "Right"] {
        b.out_trigger(&format!("Mouse Up {}", side));
    }
    b.in_string("Area", "Canvas");
    b.in_bool("Active", true);
    Box::new(NoLogic)
}

// Ops.Devices.Keyboard.KeyPressLearn ---------------------------------------------------------------

struct KeyPressLearn {
    key_code: PortId,
    mod_key: PortId,
    out_key: PortId,
}

pub fn key_press_learn(b: &mut Builder) -> Box<dyn Op> {
    let key_code = b.in_float("key code", 0.0);
    b.in_bool("canvas only", true);
    let mod_key = b.in_string("Mod Key", "none");
    b.in_bool("Enabled", true);
    b.in_bool("Prevent Default", false);
    b.in_trigger("learn"); // only works inside the editor (CABLES.UI)
    b.out_trigger("on press");
    b.out_trigger("on release");
    out_bool_num(b, "Pressed", false);
    let out_key = out_string(b, "Key");
    Box::new(KeyPressLearn { key_code, mod_key, out_key })
}

/// String.fromCharCode(n)
fn from_char_code(n: f64) -> String {
    let u = if n.is_finite() { (n.trunc().rem_euclid(65536.0)) as u32 } else { 0 };
    char::from_u32(u).unwrap_or('\u{FFFD}').to_string()
}

fn key_code_to_name(code: &Value) -> String {
    let n = code.num();
    // `!keyCode && keyCode !== 0`
    if !code.truthy() && n != 0.0 {
        return "Unidentified".into();
    }
    let name = match n {
        8.0 => "Backspace",
        9.0 => "Tab",
        12.0 => "Clear",
        13.0 => "Enter",
        16.0 => "Shift",
        17.0 => "Control",
        18.0 => "Alt",
        19.0 => "Pause",
        20.0 => "CapsLock",
        27.0 => "Escape",
        32.0 => "Space",
        33.0 => "PageUp",
        34.0 => "PageDown",
        35.0 => "End",
        36.0 => "Home",
        37.0 => "ArrowLeft",
        38.0 => "ArrowUp",
        39.0 => "ArrowRight",
        40.0 => "ArrowDown",
        45.0 => "Insert",
        46.0 => "Delete",
        112.0 => "F1",
        113.0 => "F2",
        114.0 => "F3",
        115.0 => "F4",
        116.0 => "F5",
        117.0 => "F6",
        118.0 => "F7",
        119.0 => "F8",
        120.0 => "F9",
        121.0 => "F10",
        122.0 => "F11",
        123.0 => "F12",
        144.0 => "NumLock",
        145.0 => "ScrollLock",
        224.0 => "Meta",
        _ => return from_char_code(n),
    };
    name.into()
}

impl Op for KeyPressLearn {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.key_code || p == self.mod_key {
            let mut name = key_code_to_name(e.get(self.key_code));
            let m = e.get(self.mod_key).as_str();
            if !m.is_empty() && m != "none" {
                let mut c = m.chars();
                let first = c.next().map(|f| f.to_uppercase().collect::<String>()).unwrap_or_default();
                name = format!("{}{}-{}", first, c.as_str(), name);
            }
            e.set(self.out_key, Value::Str(name.into()));
        }
    }
}

// Ops.Devices.TouchScreen --------------------------------------------------------------------------

pub fn touch_screen(b: &mut Builder) -> Box<dyn Op> {
    b.in_bool("Disable Scaling", true);
    b.in_bool("Disable Scroll", true);
    b.in_bool("HDPI Coordinates", false);
    b.in_bool("Active", true);
    let touched = b.out_number("Touched");
    b.e.ports[touched].value = Value::Bool(false); // op.outNumber("Touched", false)
    b.out_number("Fingers");
    for f in ["Finger 1", "Finger 2"] {
        b.out_number(&format!("{} X", f));
        b.out_number(&format!("{} Y", f));
        b.out_number(&format!("{} Force", f));
    }
    b.in_string("Area", "Canvas");
    b.out_array("Events");
    b.in_bool("Normalize Coordinates", false);
    b.in_bool("Flip Y", false);
    b.out_trigger("Touch Start");
    b.out_trigger("Touch End");
    Box::new(NoLogic)
}

// Ops.Devices.Mobile.Pinch -------------------------------------------------------------------------

struct Pinch {
    scale: PortId,
}

pub fn pinch(b: &mut Builder) -> Box<dyn Op> {
    b.in_bool("Enabled", true);
    b.in_float("Min Scale", 0.0);
    b.in_float("Max Scale", 4.0);
    b.in_trigger("Reset Scale");
    b.in_bool("Limit", true);
    let scale = b.out_number("Scale");
    b.e.ports[scale].value = Value::Num(1.0);
    b.out_object("Event Details");
    b.out_number("Delta");
    Box::new(Pinch { scale })
}

impl Op for Pinch {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        // reset(): without pinch gestures the scale is the initial 1
        e.set_num(self.scale, 1.0);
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

// Ops.Html.FullscreenMode --------------------------------------------------------------------------

pub fn fullscreen_mode(b: &mut Builder) -> Box<dyn Op> {
    // Requests need a user gesture in the browser; without one the state stays "not fullscreen".
    b.in_trigger("Request Fullscreen");
    b.in_trigger("Exit Fullscreen");
    b.in_string("Element", "Canvas");
    out_bool_num(b, "Is Fullscreen", false);
    out_bool_num(b, "Supported", true); // document.fullscreenEnabled
    Box::new(NoLogic)
}

// Ops.Html.ScrollPosition --------------------------------------------------------------------------

pub fn scroll_position(b: &mut Builder) -> Box<dyn Op> {
    // the canvas page does not scroll: pageXOffset / pageYOffset are 0
    b.out_number("left");
    b.out_number("top");
    Box::new(NoLogic)
}

// Ops.Gl.Performance -------------------------------------------------------------------------------

struct Performance {
    active: PortId,
    next: PortId,
    fps: PortId,
    frame_count: f64,
    /// Date.now() of the start of the current one-second window (0: not started)
    fps_start: f64,
}

pub fn performance(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exe");
    let active = b.in_bool("Active", true);
    b.in_bool("Visible", true);
    b.in_bool("Measure GPU", true);
    let next = b.out_trigger("childs");
    b.in_string("Position", "top");
    b.in_bool("Open", false);
    b.in_bool("Smooth Graph", true);
    b.in_float("Scale", 3.0);
    b.in_float("Size", 128.0);
    b.out_object("Canvas"); // the graph canvas of the overlay, which is not drawn here
    b.out_object("Count Per Second Data");
    let fps = b.out_number("FPS");
    Box::new(Performance { active, next, fps, frame_count: 0.0, fps_start: 0.0 })
}

impl Op for Performance {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if e.bool(self.active) {
            self.frame_count += 1.0;
            // Date.now() on the patch clock (the frame protocol's virtual Date.now)
            let now = 1_700_000_000_000.0 + e.now * 1000.0;
            if self.fps_start == 0.0 {
                self.fps_start = now;
            }
            if now - self.fps_start >= 1000.0 {
                e.set_num(self.fps, self.frame_count);
                self.frame_count = 0.0;
                self.fps_start = now;
            }
        }
        e.trigger(self.next);
    }
}

// Ops.Gl.SaveScreenShot_v3 -------------------------------------------------------------------------

struct SaveScreenShotV3 {
    finished: PortId,
}

pub fn save_screenshot_v3(b: &mut Builder) -> Box<dyn Op> {
    b.in_string("Filename", "cables");
    b.in_trigger("Screenshot");
    Box::new(SaveScreenShotV3 { finished: b.out_trigger("Finished") })
}

impl Op for SaveScreenShotV3 {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        // No file is written. The browser fires "Finished" once the download was started
        // (asynchronously, >= 100 ms later); here it follows the request directly.
        e.trigger(self.finished);
    }
}
