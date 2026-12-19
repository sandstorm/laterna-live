//! Ops.Array.PointArray.PointsSphereRandom

use std::rc::Rc;
use crate::engine::{Builder, Engine, MAX_ELEMENTS, Op, PortId, Value};
use crate::ops::array::util::{js_loop_count, set_array_twice};
use crate::ops::js::js_round;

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
