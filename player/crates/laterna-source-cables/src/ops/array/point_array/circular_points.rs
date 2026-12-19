//! Ops.Array.PointArray.CircularPoints_v2

use std::rc::Rc;
use crate::engine::{Builder, Engine, MAX_ELEMENTS, Op, PortId, Value};
use crate::ops::js::js_max_signed_zero;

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
