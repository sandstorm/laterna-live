//! Ops.Array.TransformArray3 (legacy)

use std::rc::Rc;
use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::array::util::set_array_twice;

struct TransformArray3 {
    arr: PortId,
    translate: [PortId; 3],
    scale: [PortId; 3],
    rotate: [PortId; 3],
    next: PortId,
    out: PortId,
    needs_calc: bool,
}

pub fn transform_array3(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Transform");
    Box::new(TransformArray3 {
        arr: b.in_array("Array"),
        translate: [b.in_float("Translate X", 0.0), b.in_float("Translate Y", 0.0), b.in_float("Translate Z", 0.0)],
        scale: [b.in_float("Scale X", 1.0), b.in_float("Scale Y", 1.0), b.in_float("Scale Z", 1.0)],
        rotate: [b.in_float("Rotation X", 0.0), b.in_float("Rotation Y", 0.0), b.in_float("Rotation Z", 0.0)],
        next: b.out_trigger("Next"),
        out: b.out_array("Result"),
        needs_calc: true,
    })
}

/// gl-matrix vec3.rotateX/Y/Z around the origin (the op passes a zero vec3), f32 in and out.
fn rotate_axis(a: [f32; 3], axis: usize, rad: f64) -> [f32; 3] {
    let [x, y, z] = a.map(|c| c as f64);
    let (s, c) = (rad.sin(), rad.cos());
    let r = match axis {
        0 => [x, y * c - z * s, y * s + z * c],
        1 => [z * s + x * c, y, z * c - x * s],
        _ => [x * c - y * s, x * s + y * c, z],
    };
    r.map(|v| (v + 0.0) as f32) // out = r + origin
}

impl Op for TransformArray3 {
    fn changed(&mut self, _e: &mut Engine, _p: PortId) {
        self.needs_calc = true;
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let Value::Arr(arr) = e.get(self.arr).clone() else {
            e.set(self.out, Value::None);
            return;
        };
        if self.needs_calc {
            let n = |p: PortId| e.num(p);
            let (t, s) = (self.translate.map(n), self.scale.map(n));
            let rot = self.rotate.map(|p| n(p) * crate::glm::DEG2RAD);
            let mut m = Vec::with_capacity(arr.len() + 2);
            for i in (0..arr.len()).step_by(3) {
                // e[i + k] is undefined (NaN) past the end of a length that is no multiple of 3
                let comp = |k: usize| arr.get(i + k).copied().unwrap_or(f64::NAN) * s[k] + t[k];
                // vec3.set into a Float32Array, then rotateX, rotateY, rotateZ (always, also by 0)
                let mut h = [comp(0) as f32, comp(1) as f32, comp(2) as f32];
                for (axis, &rad) in rot.iter().enumerate() {
                    h = rotate_axis(h, axis, rad);
                }
                m.extend(h.map(|c| c as f64));
            }
            self.needs_calc = false;
            set_array_twice(e, self.out, Value::Arr(Rc::new(m)));
        }
        e.trigger(self.next);
    }
}
