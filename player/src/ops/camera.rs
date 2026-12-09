//! View matrix ops: Ops.Graphics.OrbitControls_v3, Ops.Gl.Matrix.OrbitControls (old),
//! Ops.Graphics.TransformView and Ops.Gl.Matrix.TransformView (old, same behaviour).
//!
//! The native player has no pointer input, so the orbit controls show their initial view:
//! the matrix math (initial radius / axis, smoothing, rot y limits) is ported 1:1.

use crate::engine::{Builder, Engine, Op, PortId};
use crate::glm::{self, Mat4, DEG2RAD};

const RAD2DEG: f64 = 180.0 / std::f64::consts::PI;
const EPSILON: f64 = 0.000001;

type V3 = [f64; 3];

/// vec3 in a Float32Array
fn f32v(v: V3) -> V3 {
    v.map(|x| x as f32 as f64)
}

/// mat4.lookAt (gl-matrix)
pub(super) fn look_at(eye: V3, center: V3, up: V3) -> Mat4 {
    let [ex, ey, ez] = eye;
    let [ux, uy, uz] = up;
    let [cx, cy, cz] = center;
    if (ex - cx).abs() < EPSILON && (ey - cy).abs() < EPSILON && (ez - cz).abs() < EPSILON {
        return glm::identity();
    }
    let (mut z0, mut z1, mut z2) = (ex - cx, ey - cy, ez - cz);
    let len = 1.0 / (z0 * z0 + z1 * z1 + z2 * z2).sqrt();
    z0 *= len;
    z1 *= len;
    z2 *= len;
    let (mut x0, mut x1, mut x2) = (uy * z2 - uz * z1, uz * z0 - ux * z2, ux * z1 - uy * z0);
    let len = (x0 * x0 + x1 * x1 + x2 * x2).sqrt();
    if len == 0.0 {
        (x0, x1, x2) = (0.0, 0.0, 0.0);
    } else {
        let l = 1.0 / len;
        (x0, x1, x2) = (x0 * l, x1 * l, x2 * l);
    }
    let (mut y0, mut y1, mut y2) = (z1 * x2 - z2 * x1, z2 * x0 - z0 * x2, z0 * x1 - z1 * x0);
    let len = (y0 * y0 + y1 * y1 + y2 * y2).sqrt();
    if len == 0.0 {
        (y0, y1, y2) = (0.0, 0.0, 0.0);
    } else {
        let l = 1.0 / len;
        (y0, y1, y2) = (y0 * l, y1 * l, y2 * l);
    }
    [
        x0, y0, z0, 0.0, x1, y1, z1, 0.0, x2, y2, z2, 0.0,
        -(x0 * ex + x1 * ey + x2 * ez), -(y0 * ex + y1 * ey + y2 * ez), -(z0 * ex + z1 * ey + z2 * ez), 1.0,
    ]
    .map(|v| v as f32)
}

/// mat4.rotate(out, a, rad, axis) (gl-matrix)
fn rotate(a: &Mat4, rad: f64, axis: V3) -> Mat4 {
    let [mut x, mut y, mut z] = axis;
    let len = (x * x + y * y + z * z).sqrt();
    if len < EPSILON {
        return *a;
    }
    let l = 1.0 / len;
    x *= l;
    y *= l;
    z *= l;
    let (s, c) = (rad.sin(), rad.cos());
    let t = 1.0 - c;
    let a: [f64; 16] = a.map(|v| v as f64);
    let b = [
        [x * x * t + c, y * x * t + z * s, z * x * t - y * s],
        [x * y * t - z * s, y * y * t + c, z * y * t + x * s],
        [x * z * t + y * s, y * z * t - x * s, z * z * t + c],
    ];
    let mut o = a;
    for (col, bc) in b.iter().enumerate() {
        for row in 0..4 {
            o[col * 4 + row] = a[row] * bc[0] + a[4 + row] * bc[1] + a[8 + row] * bc[2];
        }
    }
    o.map(|v| v as f32)
}

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// vec3 of the camera on its circle: angle perc * 180 degrees, `r` away from the center
fn circle(perc: f64, r: f64) -> V3 {
    let deg = 360.0 * perc / 2.0 * DEG2RAD;
    f32v([deg.cos() * r, deg.sin() * r, 0.0])
}

// Ops.Graphics.OrbitControls_v3 ------------------------------------------------------------------

struct OrbitControlsV3 {
    min_dist: PortId,
    max_dist: PortId,
    min_rot_y: PortId,
    max_rot_y: PortId,
    initial_radius: PortId,
    initial_axis: PortId,
    initial_x: PortId,
    smoothness: PortId,
    identity: PortId,
    reset_port: PortId,
    trigger: PortId,
    out_radius: PortId,
    out_x_deg: PortId,
    out_y_deg: PortId,
    v_offset: V3,
    v_center: V3,
    v_up: V3,
    eye: V3,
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

pub fn orbit_controls_v3(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let min_dist = b.in_float("min distance", 1.0);
    let max_dist = b.in_float("max distance", 999999.0);
    let min_rot_y = b.in_float("min rot y", 0.0);
    let max_rot_y = b.in_float("max rot y", 0.0);
    let initial_radius = b.in_float("initial radius", 2.0);
    let initial_axis = b.in_float("initial axis y", 0.5);
    let initial_x = b.in_float("initial axis x", 0.25);
    let smoothness = b.in_float("Smoothness", 1.0);
    b.in_float("Speed X", 1.0);
    b.in_float("Speed Y", 1.0);
    b.in_bool("Active", true);
    b.in_bool("Allow Panning", true);
    b.in_bool("Allow Zooming", true);
    b.in_bool("Allow Rotation", true);
    b.in_bool("restricted", true);
    let identity = b.in_bool("Identity", true);
    let reset_port = b.in_trigger("Reset");
    let mut op = OrbitControlsV3 {
        min_dist, max_dist, min_rot_y, max_rot_y, initial_radius, initial_axis, initial_x, smoothness, identity, reset_port,
        trigger: b.out_trigger("trigger"),
        out_radius: b.out_number("radius"),
        out_x_deg: b.out_number("Rot X"),
        out_y_deg: b.out_number("Rot Y"),
        v_offset: [0.0; 3],
        v_center: [0.0; 3],
        v_up: [0.0, 1.0, 0.0],
        eye: [0.0; 3],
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
    // eye = circlePos(0); updateSmoothness(); reset();
    op.eye = op.circle_pos(b.e, 0.0);
    op.update_smoothness(b.e);
    op.reset(b.e);
    Box::new(op)
}

impl OrbitControlsV3 {
    fn clamp_radius(&mut self, e: &mut Engine) {
        if self.radius < e.num(self.min_dist) {
            self.radius = e.num(self.min_dist);
        }
        if self.radius > e.num(self.max_dist) {
            self.radius = e.num(self.max_dist);
        }
        e.set_num(self.out_radius, self.radius);
    }

    /// circlePos / circlePosi
    fn circle_pos(&mut self, e: &mut Engine, perc: f64) -> V3 {
        self.clamp_radius(e);
        circle(perc, self.radius)
    }

    fn update_smoothness(&mut self, e: &Engine) {
        self.divisor = e.num(self.smoothness) * 10.0 + 1.0;
    }

    fn reset(&mut self, e: &mut Engine) {
        let full = std::f64::consts::PI * 2.0;
        let half = std::f64::consts::PI;
        let mut off = 0.0;
        if self.px % full < -half {
            off = -full;
            self.px %= -full;
        } else if self.px % full > half {
            off = full;
            self.px %= full;
        } else {
            self.px %= full;
        }
        self.py %= std::f64::consts::PI;
        self.v_offset = [0.0; 3];
        self.v_center = [0.0; 3];
        self.v_up = [0.0, 1.0, 0.0];
        self.perc_x = e.num(self.initial_x) * std::f64::consts::PI * 2.0 + off;
        self.perc_y = e.num(self.initial_axis) - 0.5;
        self.radius = e.num(self.initial_radius);
        self.eye = self.circle_pos(e, self.perc_y);
    }

    fn ip(&self, val: f64, goal: f64) -> f64 {
        if self.initializing { goal } else { val + (goal - val) / self.divisor }
    }
}

impl Op for OrbitControlsV3 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.smoothness {
            self.update_smoothness(e);
        } else if p == self.initial_radius {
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
        let mut deg_y = (self.py + 0.5) * 180.0;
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
        let deg_x = self.px * RAD2DEG;
        e.set_num(self.out_y_deg, deg_y);
        e.set_num(self.out_x_deg, deg_x);
        self.eye = self.circle_pos(e, self.py);
        let temp_eye = f32v(add(self.eye, self.v_offset));
        let temp_center = f32v(add(self.v_center, self.v_offset));
        for i in 0..3 {
            self.final_eye[i] = self.ip(self.final_eye[i], temp_eye[i]) as f32 as f64;
            self.final_center[i] = self.ip(self.final_center[i], temp_center[i]) as f32 as f64;
        }
        let mut v = if e.bool(self.identity) { glm::identity() } else { e.cgl.v_matrix };
        let view = rotate(&look_at(self.final_eye, self.final_center, self.v_up), self.px, self.v_up);
        v = glm::multiply(&v, &view);
        e.cgl.set_view(v);
        e.trigger(self.trigger);
        e.cgl.pop_view_matrix();
        self.initializing = false;
    }
}

// Ops.Gl.Matrix.OrbitControls (old) --------------------------------------------------------------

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

// Ops.Graphics.TransformView / Ops.Gl.Matrix.TransformView ----------------------------------------

struct TransformView {
    pos: [PortId; 3],
    scale: PortId,
    rot: [PortId; 3],
    trigger: PortId,
}

pub fn transform_view(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let pos = [b.in_float("posX", 0.0), b.in_float("posY", 0.0), b.in_float("posZ", 0.0)];
    // inFloat("scale") is 0, then scale.set(1.0) in the constructor
    let scale = b.in_float("scale", 1.0);
    let rot = [b.in_float("rotX", 0.0), b.in_float("rotY", 0.0), b.in_float("rotZ", 0.0)];
    Box::new(TransformView { pos, scale, rot, trigger: b.out_trigger("trigger") })
}

impl Op for TransformView {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        // The ops' dirty flags never reset (the reset assigns to the handler names), so the
        // matrix is rebuilt on every frame from the current values.
        let pos = self.pos.map(|p| e.num(p));
        let mut m = glm::identity();
        if pos != [0.0; 3] {
            m = glm::translate(&m, pos.map(|x| x as f32));
        }
        let r = self.rot.map(|p| e.num(p));
        if r[0] != 0.0 {
            m = glm::rotate_x(&m, r[0] * DEG2RAD);
        }
        if r[1] != 0.0 {
            m = glm::rotate_y(&m, r[1] * DEG2RAD);
        }
        if r[2] != 0.0 {
            m = glm::rotate_z(&m, r[2] * DEG2RAD);
        }
        let s = e.num(self.scale);
        if s != 0.0 {
            m = glm::scale(&m, [s as f32; 3]);
        }
        e.cgl.push_view_matrix();
        let v = glm::multiply(&e.cgl.v_matrix, &m);
        e.cgl.set_view(v);
        e.trigger(self.trigger);
        e.cgl.pop_view_matrix();
    }
}
