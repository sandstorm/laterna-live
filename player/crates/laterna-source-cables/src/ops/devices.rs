//! Ops.Devices.*: mouse, keyboard, touch. The native player has no pointer or keyboard events, so these ops
//! produce what the JavaScript ops produce in a page nobody interacts with: their initial values and the values
//! the port logic derives on load.

use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::Registry;
use crate::ops::html::{NoLogic, out_bool_num, out_string};
use crate::ops::js::round_half_up;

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
            let s = round_half_up((target - line).abs() / speed);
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

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Devices.Keyboard.KeyPressLearn", key_press_learn);
    r.insert("Ops.Devices.Mobile.Pinch", pinch);
    r.insert("Ops.Devices.Mouse.Mouse_v2", mouse_v2);
    r.insert("Ops.Devices.Mouse.Mouse_v3", mouse_v3);
    r.insert("Ops.Devices.Mouse.Mouse_v4", mouse_v4);
    r.insert("Ops.Devices.Mouse.MouseButtons", mouse_buttons);
    r.insert("Ops.Devices.TouchScreen", touch_screen);
}
