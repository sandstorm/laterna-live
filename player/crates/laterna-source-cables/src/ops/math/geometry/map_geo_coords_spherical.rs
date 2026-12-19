use crate::engine::{Builder, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::func;
use super::js_math::PI;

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
