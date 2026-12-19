//! Ops.Array.PointArray.*: arrays of xyz points.

use crate::engine::{Builder, Engine, MAX_ELEMENTS, Op, PortId, Value};
use crate::ops::Registry;
use crate::ops::array::util::{groups, js_loop_count, nums, set_array_twice};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::js::{js_max_signed_zero, js_round};
use std::rc::Rc;

// Ops.Array.PointArray.PointsSphereRandom ------------------------------------------------------------

struct PointsSphereRandom {
    num: PortId,
    size: PortId,
    seed: PortId,
    dist_rand: PortId,
    distrib: PortId,
    out: PortId,
    out_total: PortId,
    out_length: PortId,
}

pub fn points_sphere_random(b: &mut Builder) -> Box<dyn Op> {
    let mut op = PointsSphereRandom {
        num: b.in_float("Amount of points", 100.0),
        size: b.in_float("Sphere size", 1.0),
        seed: b.in_float("Random seed", 0.0),
        dist_rand: b.in_float("Random distance from sphere", 0.0),
        distrib: b.in_string("Distribution", "Uniform"),
        out: b.out_array("Array out"),
        out_total: b.out_number("Total points"),
        out_length: b.out_number("Array length"),
    };
    b.e.set(op.out, Value::Arr(Rc::new(vec![])));
    op.generate(b.e);
    Box::new(op)
}

impl PointsSphereRandom {
    fn generate(&mut self, e: &mut Engine) {
        let num = e.limit("PointsSphereRandom", e.num(self.num), MAX_ELEMENTS / 3.0);
        let len = js_round(num) * 3.0;
        if len.is_nan() {
            return; // verts.length = NaN throws in JavaScript
        }
        let mut verts = vec![f64::NAN; len.max(0.0) as usize];
        e.random_seed = e.num(self.seed);
        // quat.create / vec3.create are Float32Arrays: every store rounds to f32
        let mut q = [0f32; 4];
        let mut v = [0f32; 3];
        let dist = match e.get(self.distrib).as_str().as_str() {
            "Poles" => 1,
            "Half" => 2,
            _ => 0,
        };
        let d_rand = e.num(self.dist_rand);
        let size = e.num(self.size);
        for i in 0..js_loop_count(num) {
            for c in q.iter_mut() {
                let r = e.seeded_random();
                *c = if dist == 0 { r * 2.0 - 1.0 } else { r } as f32;
            }
            // quat.normalize (vec4.normalize)
            let [x, y, z, w] = q.map(|c| c as f64);
            let mut l = x * x + y * y + z * z + w * w;
            if l > 0.0 {
                l = 1.0 / l.sqrt();
            }
            q = [(x * l) as f32, (y * l) as f32, (z * l) as f32, (w * l) as f32];

            v[0] = if dist != 2 && i % 2 == 0 { -size } else { size } as f32;
            v[1] = 0.0;
            v[2] = 0.0;
            if d_rand != 0.0 {
                v[0] = (v[0] as f64 - e.random.next() * d_rand) as f32; // Math.random()
            }
            v = transform_quat(v, q);
            if verts.len() < i * 3 + 3 {
                verts.resize(i * 3 + 3, f64::NAN);
            }
            for k in 0..3 {
                verts[i * 3 + k] = v[k] as f64;
            }
        }
        let n = verts.len() as f64;
        set_array_twice(e, self.out, Value::Arr(Rc::new(verts)));
        e.set_num(self.out_total, n / 3.0);
        e.set_num(self.out_length, n);
    }
}

/// gl-matrix vec3.transformQuat (Float32Array in and out, f64 arithmetic)
fn transform_quat(a: [f32; 3], q: [f32; 4]) -> [f32; 3] {
    let [qx, qy, qz, qw] = q.map(|c| c as f64);
    let [vx, vy, vz] = a.map(|c| c as f64);
    let mut tx = qy * vz - qz * vy;
    let mut ty = qz * vx - qx * vz;
    let mut tz = qx * vy - qy * vx;
    tx += tx;
    ty += ty;
    tz += tz;
    [
        (vx + qw * tx + qy * tz - qz * ty) as f32,
        (vy + qw * ty + qz * tx - qx * tz) as f32,
        (vz + qw * tz + qx * ty - qy * tx) as f32,
    ]
}

impl Op for PointsSphereRandom {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        self.generate(e);
    }
    fn link_changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.out {
            self.generate(e); // outArray.onLinkChanged = generate
        }
    }
}

// Ops.Array.PointArray.CircularPoints_v2 -------------------------------------------------------

struct CircularPointsV2 {
    radius: PortId,
    segments: PortId,
    percent: PortId,
    round_offset: PortId,
    point_rad_offset: PortId,
    offset: PortId,
    point_offset: PortId,
    point_offset_z: PortId,
    offset_rot: PortId,
    rotation: PortId,
    plane: PortId,
    close: PortId,
    direction: PortId,
    out: PortId,
    out_rot: PortId,
    out_total: PortId,
    out_length: PortId,
}

pub fn circular_points_v2(b: &mut Builder) -> Box<dyn Op> {
    let mut op = CircularPointsV2 {
        radius: b.in_float("Radius", 1.0),
        segments: b.in_float("Round Segments", 40.0),
        percent: b.in_float("Rounds", 1.0),
        round_offset: b.in_float("Radius Add Round", 0.0),
        point_rad_offset: b.in_float("Radius Add Point", 0.0),
        offset: b.in_float("Offset", 0.0),
        point_offset: b.in_float("Point Offset XY", 0.0),
        point_offset_z: b.in_float("Point Offset Z", 0.0),
        offset_rot: b.in_float("Offset rotation", 0.0),
        rotation: b.in_float("Rotate", 0.0),
        plane: b.in_string("Plane", "XY"),
        close: b.in_bool("Loop", false),
        direction: b.in_string("Rotation Direction", "Anticlockwise"),
        out: b.out_array("Points"),
        out_rot: b.out_array("Rotation"),
        out_total: b.out_number("Total points"),
        out_length: b.out_number("Array lengths"),
    };
    op.calc(b.e);
    Box::new(op)
}

impl CircularPointsV2 {
    fn calc(&mut self, e: &mut Engine) {
        let segs = js_max_signed_zero(3.0, e.num(self.segments).floor());
        let deg = std::f64::consts::PI / 180.0;
        let offset_rot = e.num(self.offset_rot) * deg;
        let r = e.num(self.radius);
        let off_z = e.num(self.point_offset_z);
        let mul = if e.get(self.direction).as_str() == "Clockwise" { -1.0 } else { 1.0 };
        let (percent, point_offset, offset) = (e.num(self.percent), e.num(self.point_offset), e.num(self.offset));
        let (round_off, rot, prad) = (e.num(self.round_offset), e.num(self.rotation), e.num(self.point_rad_offset));
        let plane = e.get(self.plane).as_str();
        let mut points = Vec::new();
        let mut rots = Vec::new();
        let mut i = 0.0;
        let end = e.limit("CircularPoints", segs * percent, MAX_ELEMENTS / 3.0);
        while i < end {
            let progress = i * point_offset + offset;
            let radius_off = (i / segs).floor() * round_off;
            let mut a = (360.0 / segs) * (i + progress) * deg;
            a *= mul;
            a += rot * deg;
            let pos_r = r + radius_off + prad * i;
            let (x, y, z) = (a.cos() * pos_r, a.sin() * pos_r, i * off_z);
            let d = (a - offset_rot) * (180.0 / std::f64::consts::PI);
            match plane.as_str() {
                "XY" => {
                    rots.extend([0.0, 0.0, d]);
                    points.extend([x, y, z]);
                }
                "XZ" => {
                    rots.extend([0.0, -d, 0.0]);
                    points.extend([x, z, y]);
                }
                "YZ" => {
                    rots.extend([d, 0.0, 0.0]);
                    points.extend([z, x, y]);
                }
                _ => {}
            }
            i += 1.0;
        }
        if e.bool(self.close) {
            // points[0..3] are undefined on an empty array -> NaN as numbers
            let p0: Vec<f64> = (0..3).map(|k| points.get(k).copied().unwrap_or(f64::NAN)).collect();
            let r0: Vec<f64> = (0..3).map(|k| rots.get(k).copied().unwrap_or(f64::NAN)).collect();
            points.extend(p0);
            rots.extend(r0);
        }
        let n = points.len() as f64;
        e.set(self.out, Value::Arr(Rc::new(points)));
        e.set(self.out_rot, Value::Arr(Rc::new(rots)));
        e.set_num(self.out_total, n / 3.0);
        e.set_num(self.out_length, n);
    }
}

impl Op for CircularPointsV2 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        self.calc(e);
    }
}

// Ops.Array.PointArray.SubdivideArray3_v2 ---------------------------------------------------------------

/// arr[i] = v on a JS array (grows with holes)
fn put(arr: &mut Vec<f64>, i: isize, v: f64) {
    if i < 0 {
        return;
    }
    let i = i as usize;
    if i >= arr.len() {
        arr.resize(i + 1, f64::NAN);
    }
    arr[i] = v;
}

pub fn subdivide_array3_v2(b: &mut Builder) -> Box<dyn Op> {
    let mut arr: Vec<f64> = vec![];
    let ports = [A("Points"), F("Num Subdivs", 5.0), B("Smooth", true), B("Loop", false), B("Bezier Start/End Points", true), OA("Result")];
    func(b, &ports, false, move |c, ev| {
        if !matches!(ev, Ev::Change(0..=4)) {
            return;
        }
        let Some(pts) = c.arr(0) else {
            c.setv(5, Value::None);
            return;
        };
        if pts.len() < 3 {
            return;
        }
        let subd = c.limit("SubdivideArray3", c.n(1).floor(), (MAX_ELEMENTS / pts.len() as f64).floor().max(1.0));
        let at = |i: isize| if i >= 0 { pts.get(i as usize).copied().unwrap_or(f64::NAN) } else { f64::NAN };
        let len = pts.len() as isize;
        if subd > 0.0 && !c.b(2) {
            let s = subd as isize;
            let new_len = (len - 3) * s + 3;
            arr.resize(new_len.max(0) as usize, f64::NAN);
            let mut count = 0;
            let mut i = 0;
            while i < len - 3 {
                for j in 0..s {
                    for k in 0..3 {
                        put(&mut arr, count, at(i + k) + (at(i + k + 3) - at(i + k)) * j as f64 / subd);
                        count += 1;
                    }
                }
                i += 3;
            }
            for k in 0..3 {
                put(&mut arr, new_len - 3 + k, at(len - 3 + k));
            }
        } else if subd > 0.0 && c.b(2) {
            let s = subd as isize;
            let ends = c.b(4);
            let mut new_len = (len - 6) * (s - 1);
            if ends {
                new_len += 6;
            }
            arr.resize(new_len.unsigned_abs(), f64::NAN);
            let mut count: isize = 0;
            if ends {
                for k in 0..3 {
                    put(&mut arr, k, at(k));
                }
                count = 3;
            }
            let do_loop = c.b(3);
            let idx = |i: isize| if do_loop { i % (len - 3) } else { i };
            let endi = if do_loop { len } else { len - 3 };
            let ip = |x0: f64, x1: f64, x2: f64, t: f64| x0 * (1.0 - t) * (1.0 - t) + 2.0 * x1 * (1.0 - t) * t + x2 * t * t;
            let mut i = 3;
            while i < endi {
                for j in 0..s {
                    for k in 0..3 {
                        let p = ip((at(idx(i + k - 3)) + at(idx(i + k))) / 2.0, at(idx(i + k)), (at(idx(i + k + 3)) + at(idx(i + k))) / 2.0, j as f64 / subd);
                        put(&mut arr, count, p);
                        count += 1;
                    }
                }
                i += 3;
            }
            if do_loop {
                for k in 0..3 {
                    let v = arr.get(k).copied().unwrap_or(f64::NAN);
                    put(&mut arr, count + k as isize, v);
                }
                count += 3;
            }
            if ends {
                // arr[count - 0], arr[count + 1], arr[count + 2] (sic)
                put(&mut arr, count, at(len - 3));
                put(&mut arr, count + 1, at(len - 2));
                put(&mut arr, count + 2, at(len - 1));
            }
        }
        if subd == 0.0 {
            arr = pts.to_vec();
        }
        c.set_arr(5, arr.clone());
    })
}

pub fn loop_array3(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array in"), OA("Array out")], false, |c, ev| {
        if !ev.changed(&[0]) { return; }
        let Some(a) = nums(c, 0) else { return c.setv(1, Value::None) };
        let mut out: Vec<f64> = groups(&a, 3).flatten().collect();
        out.extend((0..3).map(|k| a.get(k).copied().unwrap_or(f64::NAN)));
        c.setv(1, Value::None);
        c.set_arr(1, out);
    })
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Array.PointArray.CircularPoints_v2", circular_points_v2);
    r.insert("Ops.Array.PointArray.LoopArray3", loop_array3);
    r.insert("Ops.Array.PointArray.PointsSphereRandom", points_sphere_random);
    r.insert("Ops.Array.PointArray.SubdivideArray3_v2", subdivide_array3_v2);
}
