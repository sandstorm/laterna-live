//! Ops.Gl.Matrix.OrbitControls (old)

use crate::engine::{Builder, Engine, Op, PortId};
use crate::glm;
use super::look_at::{V3, look_at};
use super::orbit::{RAD2DEG, add, circle, f32v, rotate};

struct OrbitControlsV1 {
    min_dist: PortId,
    max_dist: PortId,
    min_rot_y: PortId,
    max_rot_y: PortId,
    initial_radius: PortId,
    initial_axis: PortId,
    initial_x: PortId,
    mul: PortId,
    smoothness: PortId,
    reset_port: PortId,
    trigger: PortId,
    out_radius: PortId,
    out_x_deg: PortId,
    out_y_deg: PortId,
    eye: V3,
    v_offset: V3,
    v_center: V3,
    v_up: V3,
    final_eye: V3,
    final_center: V3,
    radius: f64,
    perc_x: f64,
    perc_y: f64,
    px: f64,
    py: f64,
    divisor: f64,
    initializing: bool,
    last_py: f64,
}

pub fn orbit_controls_v1(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    // values after the constructor's mul.set(1), min.set(.05), max.set(99999), axis y .5,
    // axis x .25, radius .05
    let min_dist = b.in_float("min distance", 0.05);
    let max_dist = b.in_float("max distance", 99999.0);
    let min_rot_y = b.in_float("min rot y", 0.0);
    let max_rot_y = b.in_float("max rot y", 0.0);
    let initial_radius = b.in_float("initial radius", 0.05);
    let initial_axis = b.in_float("initial axis y", 0.5);
    let initial_x = b.in_float("initial axis x", 0.25);
    let mul = b.in_float("mul", 1.0);
    let smoothness = b.in_float("Smoothness", 1.0);
    b.in_float("Speed X", 1.0);
    b.in_float("Speed Y", 1.0);
    b.in_bool("Active", true);
    b.in_bool("Allow Panning", true);
    b.in_bool("Allow Zooming", true);
    b.in_bool("Allow Rotation", true);
    b.in_bool("restricted", true);
    b.in_bool("Pointerlock", false);
    let trigger = b.out_trigger("trigger");
    let out_radius = b.out_number("radius");
    let out_x_deg = b.out_number("Rot X");
    let out_y_deg = b.out_number("Rot Y");
    let reset_port = b.in_trigger("Reset");
    let mut op = OrbitControlsV1 {
        min_dist, max_dist, min_rot_y, max_rot_y, initial_radius, initial_axis, initial_x, mul, smoothness, reset_port, trigger, out_radius, out_x_deg, out_y_deg,
        eye: [0.0; 3],
        v_offset: [0.0; 3],
        v_center: [0.0; 3],
        v_up: [0.0, 1.0, 0.0],
        final_eye: [0.0; 3],
        final_center: [0.0; 3],
        radius: 5.0,
        perc_x: 0.0,
        perc_y: 0.0,
        px: 0.0,
        py: 0.0,
        divisor: 1.0,
        initializing: true,
        last_py: 0.0,
    };
    op.divisor = 10.0 * b.e.num(smoothness) + 1.0;
    op.eye = op.circle_pos(b.e, 0.0);
    // s.set(.25): onChange
    op.perc_x = b.e.num(initial_x) * std::f64::consts::PI * 2.0;
    op.px = op.perc_x;
    // i.set(.05): onChange
    op.radius = b.e.num(initial_radius);
    op.reset(b.e);
    Box::new(op)
}

impl OrbitControlsV1 {
    /// K(perc)
    fn circle_pos(&mut self, e: &mut Engine, perc: f64) -> V3 {
        let t = e.num(self.mul);
        if self.radius < e.num(self.min_dist) * t {
            self.radius = e.num(self.min_dist) * t;
        }
        if self.radius > e.num(self.max_dist) * t {
            self.radius = e.num(self.max_dist) * t;
        }
        e.set_num(self.out_radius, self.radius * t);
        circle(perc, self.radius * t)
    }

    /// W()
    fn reset(&mut self, e: &mut Engine) {
        let full = std::f64::consts::PI * 2.0;
        self.px %= full;
        self.py %= full;
        self.v_offset = [0.0; 3];
        self.v_center = [0.0; 3];
        self.v_up = [0.0, 1.0, 0.0];
        self.perc_x = e.num(self.initial_x) * full;
        self.perc_y = e.num(self.initial_axis) - 0.5;
        self.radius = e.num(self.initial_radius);
        self.eye = self.circle_pos(e, self.perc_y);
    }

    fn ip(&self, val: f64, goal: f64) -> f64 {
        if self.initializing { goal } else { val + (goal - val) / self.divisor }
    }
}

impl Op for OrbitControlsV1 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.smoothness {
            self.divisor = 10.0 * e.num(self.smoothness) + 1.0;
        } else if p == self.initial_radius {
            self.radius = e.num(self.initial_radius);
            self.reset(e);
        } else if p == self.initial_x {
            self.perc_x = e.num(self.initial_x) * std::f64::consts::PI * 2.0;
            self.px = self.perc_x;
        } else if p == self.initial_axis {
            self.perc_y = e.num(self.initial_axis) - 0.5;
            self.py = self.perc_y;
            self.eye = self.circle_pos(e, self.perc_y);
        }
    }

    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.reset_port {
            self.reset(e);
            return;
        }
        e.cgl.push_view_matrix();
        self.px = self.ip(self.px, self.perc_x);
        self.py = self.ip(self.py, self.perc_y);
        let mut deg_y = 180.0 * (self.py + 0.5);
        let (min_y, max_y) = (e.num(self.min_rot_y), e.num(self.max_rot_y));
        if min_y != 0.0 && deg_y < min_y {
            deg_y = min_y;
            self.py = self.last_py;
        } else if max_y != 0.0 && deg_y > max_y {
            deg_y = max_y;
            self.py = self.last_py;
        } else {
            self.last_py = self.py;
        }
        e.set_num(self.out_y_deg, deg_y);
        e.set_num(self.out_x_deg, self.px * RAD2DEG);
        self.eye = self.circle_pos(e, self.py);
        let temp_eye = f32v(add(self.eye, self.v_offset));
        let temp_center = f32v(add(self.v_center, self.v_offset));
        for i in 0..3 {
            self.final_eye[i] = self.ip(self.final_eye[i], temp_eye[i]) as f32 as f64;
            self.final_center[i] = self.ip(self.final_center[i], temp_center[i]) as f32 as f64;
        }
        let view = rotate(&look_at(self.final_eye, self.final_center, self.v_up), self.px, self.v_up);
        let v = glm::multiply(&e.cgl.v_matrix, &view);
        e.cgl.set_view(v);
        e.trigger(self.trigger);
        e.cgl.pop_view_matrix();
        self.initializing = false;
    }
}
