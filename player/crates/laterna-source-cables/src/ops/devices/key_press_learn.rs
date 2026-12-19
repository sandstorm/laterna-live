//! Ops.Devices.Keyboard.KeyPressLearn

use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::html::{out_bool_num, out_string};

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
