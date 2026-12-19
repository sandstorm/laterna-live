//! Ops.Devices.*: mouse, keyboard, touch. The native player has no pointer or keyboard events, so these ops
//! produce what the JavaScript ops produce in a page nobody interacts with: their initial values and the values
//! the port logic derives on load.

mod key_press_learn;
mod mouse;
mod mouse_buttons;
mod pinch;
mod touch_screen;

use crate::ops::Registry;
use key_press_learn::key_press_learn;
use mouse::{mouse_v2, mouse_v3, mouse_v4};
use mouse_buttons::mouse_buttons;
use pinch::pinch;
use touch_screen::touch_screen;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Devices.Keyboard.KeyPressLearn", key_press_learn);
    r.insert("Ops.Devices.Mobile.Pinch", pinch);
    r.insert("Ops.Devices.Mouse.Mouse_v2", mouse_v2);
    r.insert("Ops.Devices.Mouse.Mouse_v3", mouse_v3);
    r.insert("Ops.Devices.Mouse.Mouse_v4", mouse_v4);
    r.insert("Ops.Devices.Mouse.MouseButtons", mouse_buttons);
    r.insert("Ops.Devices.TouchScreen", touch_screen);
}
