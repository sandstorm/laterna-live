//! Ops.Devices.Mouse.Mouse_v2

use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::html::out_bool_num;
use crate::ops::js::round_half_up;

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

// Ops.Devices.Mouse.Mouse_v4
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
