//! Ops.Math.*: trigonometry, angles, vectors, distances and map coordinates.

use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::glm::DEG2RAD;
use crate::ops::Registry;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::js::{js_max, js_min};
use crate::ops::math::arithmetic::func_unary;

/// Float32Array store
pub fn r32(x: f64) -> f64 {
    x as f32 as f64
}

/// Math.sign
fn js_sign(x: f64) -> f64 {
    if x.is_nan() || x == 0.0 { x } else { x.signum() }
}

const PI: f64 = std::f64::consts::PI;

pub fn degrees(b: &mut Builder) -> Box<dyn Op> {
    func_unary(b, "Radians", "Result", false, |v| v * 180.0 / PI)
}

pub fn radians(b: &mut Builder) -> Box<dyn Op> {
    func_unary(b, "Degrees", "Result", false, |v| v * PI / 180.0)
}

pub fn pi(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Multiply amount", 1.0), ON("Pi", PI)], false, |c, ev| {
        if ev.changed(&[0]) {
            let v = PI * c.n(0);
            c.set(1, v);
        }
    })
}

pub fn degree_to_vector(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("degree", 0.0), ON("x", 0.0), ON("y", 0.0)], false, |c, ev| {
        if ev.changed(&[0]) {
            let rad = c.n(0) * DEG2RAD;
            c.set(1, -1.0 * rad.sin());
            c.set(2, rad.cos());
        }
    })
}

pub fn atan2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("X", 0.0), F("Y", 0.0), F("Phase", 0.0), F("Frequency", 1.0), ON("Result", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1]) {
            let r = c.n(3) * c.n(0).atan2(c.n(1)) + c.n(2);
            c.set(4, r);
        }
    })
}

pub fn vector_length(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("X", 0.0), F("Y", 0.0), F("Z", 0.0), ON("Length", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1, 2]) {
            let [x, y, z] = [0, 1, 2].map(|i| r32(c.n(i)));
            c.set(3, (x * x + y * y + z * z).sqrt());
        }
    })
}

pub fn distance_2d(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("x1", 0.0), F("y1", 0.0), F("x2", 0.0), F("y2", 0.0), ON("distance", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1, 2, 3]) {
            let (xd, yd) = (c.n(2) - c.n(0), c.n(3) - c.n(1));
            c.set(4, (xd * xd + yd * yd).sqrt());
        }
    })
}

/// vec3.normalize on a Float32Array
fn normalize32(v: [f64; 3]) -> [f64; 3] {
    let v = v.map(r32);
    let mut len = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if len > 0.0 {
        len = 1.0 / len.sqrt();
    }
    v.map(|x| r32(x * len))
}

pub fn normalize(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("X", 0.0), F("Y", 0.0), F("Z", 0.0), ON("Result X", 0.0), ON("Result Y", 0.0), ON("Result Z", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1, 2]) {
            let v = normalize32([c.n(0), c.n(1), c.n(2)]);
            for k in 0..3 {
                c.set(3 + k, v[k]);
            }
        }
    })
}

pub fn circle_coordinates(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Position", 0.0), F("Radius", 1.0), F("Offset", 0.0), F("Speed", 1.0), ON("X", 0.0), ON("Y", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1, 2, 3]) {
            let r = c.n(1);
            let a = (360.0 * (c.n(0) * c.n(3) + c.n(2))) * DEG2RAD;
            c.set(4, a.sin() * r);
            c.set(5, a.cos() * r);
        }
    })
}

pub fn angle_between_points(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Point 1 X", 0.0), F("Point 1 Y", 0.0), F("Point 2 X", 0.0), F("Point 2 Y", 0.0), ON("Angle", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1, 2, 3]) {
            let theta = (c.n(1) - c.n(3)).atan2(c.n(0) - c.n(2));
            c.set(4, theta * 180.0 / PI * -1.0);
        }
    })
}

pub fn point_in_rectangle_2d(b: &mut Builder) -> Box<dyn Op> {
    let ports = [F("x", 0.0), F("y", 0.0), F("rect top", 0.0), F("rect left", 0.0), F("rect right", 0.0), F("rect bottom", 0.0), ON("Result", 0.0), ON("Pos x", 0.0), ON("Pos y", 0.0)];
    func(b, &ports, false, |c, ev| {
        if ev.changed(&[0, 1]) {
            let (x, y, top, left, right, bottom) = (c.n(0), c.n(1), c.n(2), c.n(3), c.n(4), c.n(5));
            let is_in = x > left && x < right && y > top && y < bottom;
            c.set(7, js_max(0.0, js_min(1.0, (x - left) / (right - left))));
            c.set(8, js_max(0.0, js_min(1.0, (y - top) / (bottom - top))));
            c.set_bool(6, is_in);
        }
    })
}

/// Tangent / Cosine: amplitude * f(value * frequency + phase); "asine" switches to the inverse
fn trig_op(b: &mut Builder, f: fn(f64) -> f64, inv: fn(f64) -> f64, recalc: &'static [usize]) -> Box<dyn Op> {
    let mut calc = f;
    let ports = [F("Value", 0.0), F("Phase", 0.0), F("Frequency", 1.0), F("Amplitude", 1.0), B("asine", false), ON("Result", 0.0)];
    func(b, &ports, false, move |c, ev| {
        if ev.changed(&[4]) {
            calc = if c.b(4) { inv } else { f };
        } else if ev.changed(recalc) {
            let r = c.n(3) * calc(c.n(0) * c.n(2) + c.n(1));
            c.set(5, r);
        }
    })
}

pub fn tangent(b: &mut Builder) -> Box<dyn Op> {
    trig_op(b, f64::tan, f64::atan, &[0])
}

pub fn cosine(b: &mut Builder) -> Box<dyn Op> {
    trig_op(b, f64::cos, f64::acos, &[0, 1, 2, 3])
}

pub fn butterfly_curve_v2(b: &mut Builder) -> Box<dyn Op> {
    let ports = [F("Value", 0.0), F("Wave Amount", 2.0), F("Wave Frequency", 4.0), F("Power", 1.0), ON("X", 0.0), ON("Y", 0.0)];
    func(b, &ports, true, |c, ev| {
        if ev == Ev::Init || ev.changed(&[0, 1, 2, 3]) {
            let t = c.n(0);
            let mut r = t.cos().exp() - c.n(1) * (c.n(2) * t).cos() - (t / 12.0).sin().powf(5.0);
            r = js_sign(r) * r.abs().powf(c.n(3));
            c.set(4, t.sin() * r);
            c.set(5, t.cos() * r);
        }
    })
}

pub fn cross(b: &mut Builder) -> Box<dyn Op> {
    let ports = [T("Exec"), F("X1", 0.0), F("Y1", 0.0), F("Z1", 0.0), F("X2", 0.0), F("Y2", 0.0), F("Z2", 0.0), OT("Next"), ON("X", 0.0), ON("Y", 0.0), ON("Z", 0.0)];
    func(b, &ports, false, |c, ev| {
        if ev == Ev::Trigger(0) {
            let a = [1, 2, 3].map(|i| r32(c.n(i)));
            let v = [4, 5, 6].map(|i| r32(c.n(i)));
            let r = [a[1] * v[2] - a[2] * v[1], a[2] * v[0] - a[0] * v[2], a[0] * v[1] - a[1] * v[0]].map(r32);
            for k in 0..3 {
                c.set(8 + k, r[k]);
            }
            c.trig(7);
        }
    })
}

pub fn distance_3d_v2(b: &mut Builder) -> Box<dyn Op> {
    let ports = [T("Calc"), F("x1", 0.0), F("y1", 0.0), F("z1", 0.0), F("x2", 0.0), F("y2", 0.0), F("z2", 0.0), OT("Next"), ON("distance", 0.0)];
    func(b, &ports, false, |c, ev| {
        if ev == Ev::Trigger(0) {
            let (xd, yd, zd) = (c.n(4) - c.n(1), c.n(5) - c.n(2), c.n(6) - c.n(3));
            c.set(8, (xd * xd + yd * yd + zd * zd).sqrt());
            c.trig(7);
        }
    })
}

pub fn mul_matrix_xyz(b: &mut Builder) -> Box<dyn Op> {
    let ports = [T("Update"), F("X", 0.0), F("Y", 0.0), F("Z", 0.0), A("Matrix"), OT("Next"), ON("Result X", 0.0), ON("Result Y", 0.0), ON("Result Z", 0.0)];
    func(b, &ports, false, |c, ev| {
        if ev != Ev::Trigger(0) {
            return;
        }
        let Some(m) = c.arr(4) else { return };
        let at = |i: usize| m.get(i).copied().unwrap_or(f64::NAN);
        let [x, y, z] = [1, 2, 3].map(|i| r32(c.n(i)));
        let mut w = at(3) * x + at(7) * y + at(11) * z + at(15);
        if w == 0.0 || w.is_nan() {
            w = 1.0;
        }
        let r = [
            (at(0) * x + at(4) * y + at(8) * z + at(12)) / w,
            (at(1) * x + at(5) * y + at(9) * z + at(13)) / w,
            (at(2) * x + at(6) * y + at(10) * z + at(14)) / w,
        ];
        for k in 0..3 {
            c.set(6 + k, r32(r[k]));
        }
        c.trig(5);
    })
}

/// quat.rotationTo(up, n) then mat4.fromQuat, all on Float32Arrays
fn rotation_from_normal_matrix(n: [f64; 3]) -> Vec<f64> {
    let b = normalize32(n);
    let a = [0.0, 1.0, 0.0];
    let cross = |u: [f64; 3], v: [f64; 3]| [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]].map(r32);
    let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let q: [f64; 4] = if dot < -0.999999 {
        let mut t = cross([1.0, 0.0, 0.0], a);
        if (t[0] * t[0] + t[1] * t[1] + t[2] * t[2]).sqrt() < 0.000001 {
            t = cross([0.0, 1.0, 0.0], a);
        }
        let t = normalize32(t);
        let s = (PI * 0.5).sin();
        [s * t[0], s * t[1], s * t[2], (PI * 0.5).cos()].map(r32)
    } else if dot > 0.999999 {
        [0.0, 0.0, 0.0, 1.0]
    } else {
        let t = cross(a, b);
        let q = [t[0], t[1], t[2], r32(1.0 + dot)];
        let mut len = q.iter().map(|x| x * x).sum::<f64>();
        if len > 0.0 {
            len = 1.0 / len.sqrt();
        }
        q.map(|x| r32(x * len))
    };
    let [x, y, z, w] = q;
    let (x2, y2, z2) = (x + x, y + y, z + z);
    let (xx, yx, yy, zx, zy, zz, wx, wy, wz) = (x * x2, y * x2, y * y2, z * x2, z * y2, z * z2, w * x2, w * y2, w * z2);
    [1.0 - yy - zz, yx + wz, zx - wy, 0.0, yx - wz, 1.0 - xx - zz, zy + wx, 0.0, zx + wy, zy - wx, 1.0 - xx - yy, 0.0, 0.0, 0.0, 0.0, 1.0].map(r32).to_vec()
}

const IDENTITY: [f64; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

pub fn rotation_from_normal(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Normal X", 0.0), F("Normal Y", 0.0), F("Normal Z", 0.0), T("recalculate"), OA("RotationMatrix")], true, |c, ev| match ev {
        Ev::Init => c.set_arr(4, IDENTITY.to_vec()),
        Ev::Trigger(3) => {
            let m = rotation_from_normal_matrix([c.n(0), c.n(1), c.n(2)]);
            c.set_arr(4, IDENTITY.to_vec());
            c.set_arr(4, m);
        }
        _ => {}
    })
}

pub fn mercator_coord(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Latitude", 0.0), F("Longitude", 0.0), F("MapWidth", 1.0), ON("X", 0.0), ON("Y", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1, 2]) {
            let w = c.n(2);
            let x = (c.n(1) + 180.0) * (w / 360.0);
            let lat = c.n(0) * PI / 180.0;
            let merc = (PI / 4.0 + lat / 2.0).tan().ln();
            let y = 0.5 - w * merc / (2.0 * PI);
            c.set(3, x);
            c.set(4, 0.0 - y);
        }
    })
}

pub fn map_geo_coords_spherical(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Coordinates"), F("Radius", 1.0), OA("Result")], false, |c, ev| {
        if !ev.changed(&[0, 1]) {
            return;
        }
        let Some(a) = c.arr(0) else { return c.setv(2, Value::None) };
        let r = c.n(1);
        let mut out = Vec::with_capacity(a.len() / 2 * 3);
        for p in a.chunks(2) {
            let (lat, lon) = (p[0], p.get(1).copied().unwrap_or(f64::NAN));
            let (phi, theta) = ((90.0 - lat) * (PI / 180.0), (lon + 180.0) * (PI / 180.0));
            out.extend([-(r * phi.sin() * theta.cos()), r * phi.cos(), r * phi.sin() * theta.sin()]);
        }
        c.set_arr(2, out);
    })
}

struct Sine {
    value: PortId,
    phase: PortId,
    freq: PortId,
    amp: PortId,
    asine: PortId,
    out: PortId,
}

pub fn sine(b: &mut Builder) -> Box<dyn Op> {
    Box::new(Sine {
        value: b.in_float("value", 0.0),
        phase: b.in_float("phase", 0.0),
        freq: b.in_float("frequency", 1.0),
        amp: b.in_float("amplitude", 1.0),
        asine: b.in_bool("asine", false),
        out: b.out_number("result"),
    })
}

impl Op for Sine {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.asine {
            return; // only switches the function; the next value change uses it
        }
        let x = e.num(self.value) * e.num(self.freq) + e.num(self.phase);
        let y = if e.bool(self.asine) { x.asin() } else { x.sin() };
        e.set_num(self.out, e.num(self.amp) * y);
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Math.AngleBetweenPoints", angle_between_points);
    r.insert("Ops.Math.Atan2", atan2);
    r.insert("Ops.Math.ButterflyCurve_v2", butterfly_curve_v2);
    r.insert("Ops.Math.CircleCoordinates", circle_coordinates);
    r.insert("Ops.Math.Cosine", cosine);
    r.insert("Ops.Math.Cross", cross);
    r.insert("Ops.Math.Degrees", degrees);
    r.insert("Ops.Math.DegreeToVector", degree_to_vector);
    r.insert("Ops.Math.Distance2d", distance_2d);
    r.insert("Ops.Math.Distance3d_v2", distance_3d_v2);
    r.insert("Ops.Math.MapGeoCoordsSpherical", map_geo_coords_spherical);
    r.insert("Ops.Math.MercatorCoord", mercator_coord);
    r.insert("Ops.Math.MulMatrixXyz", mul_matrix_xyz);
    r.insert("Ops.Math.Normalize", normalize);
    r.insert("Ops.Math.Pi", pi);
    r.insert("Ops.Math.PointInRectangle2d", point_in_rectangle_2d);
    r.insert("Ops.Math.Radians", radians);
    r.insert("Ops.Math.RotationFromNormal", rotation_from_normal);
    r.insert("Ops.Math.Sine", sine);
    r.insert("Ops.Math.Tangent", tangent);
    r.insert("Ops.Math.VectorLength", vector_length);
}
