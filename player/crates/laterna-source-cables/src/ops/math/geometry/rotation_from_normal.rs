use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use super::js_math::{PI, normalize32, r32};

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
