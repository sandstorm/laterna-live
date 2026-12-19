//! Ops.Math.PerlinNoise_v2
//! p5.js' noise(): 4 octaves over a 4096 table. The table is filled from Math.seededRandom when Seed changes,
//! else lazily from Math.random on the first noise() call. Integer parts go through JavaScript's int32 shifts.

use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::js::to_int32;

pub fn perlin_noise_math_v2(b: &mut Builder) -> Box<dyn Op> {
    const YWRAPB: i32 = 4;
    const YWRAP: i32 = 1 << YWRAPB;
    const ZWRAPB: i32 = 8;
    const ZWRAP: i32 = 1 << ZWRAPB;
    const SIZE: i32 = 4095;
    let ports = [F("X", 0.0), F("Y", 0.0), F("Z", 0.0), F("Scale", 4.0), F("Seed", 1.0), ON("Result", 0.0)];
    let mut perlin: Option<Vec<f64>> = None;
    func(b, &ports, false, move |c, ev| match ev {
        Ev::Change(4) => {
            c.e.random_seed = c.n(4);
            perlin = Some((0..=SIZE).map(|_| c.e.seeded_random()).collect());
        }
        Ev::Change(0..=2) => {
            let s = c.n(3);
            let p = perlin.get_or_insert_with(|| (0..=SIZE).map(|_| c.e.random.next()).collect());
            let (x, y, z) = ((c.n(0) * s).abs(), (c.n(1) * s).abs(), (c.n(2) * s).abs());
            let (mut xi, mut yi, mut zi) = (x.floor(), y.floor(), z.floor());
            let (mut xf, mut yf, mut zf) = (x - xi, y - yi, z - zi);
            let sc = |i: f64| 0.5 * (1.0 - (i * std::f64::consts::PI).cos());
            let at = |of: f64, add: i32| p[(to_int32(of + add as f64) & SIZE) as usize];
            let (mut r, mut ampl) = (0.0, 0.5);
            for _ in 0..4 {
                let mut of = xi + (to_int32(yi).wrapping_shl(YWRAPB as u32)) as f64 + (to_int32(zi).wrapping_shl(ZWRAPB as u32)) as f64;
                let (rxf, ryf) = (sc(xf), sc(yf));
                let mut n1 = at(of, 0);
                n1 += rxf * (at(of, 1) - n1);
                let mut n2 = at(of, YWRAP);
                n2 += rxf * (at(of, YWRAP + 1) - n2);
                n1 += ryf * (n2 - n1);
                of += ZWRAP as f64;
                n2 = at(of, 0);
                n2 += rxf * (at(of, 1) - n2);
                let mut n3 = at(of, YWRAP);
                n3 += rxf * (at(of, YWRAP + 1) - n3);
                n2 += ryf * (n3 - n2);
                n1 += sc(zf) * (n2 - n1);
                r += n1 * ampl;
                ampl *= 0.5;
                xi = to_int32(xi).wrapping_shl(1) as f64;
                xf *= 2.0;
                yi = to_int32(yi).wrapping_shl(1) as f64;
                yf *= 2.0;
                zi = to_int32(zi).wrapping_shl(1) as f64;
                zf *= 2.0;
                if xf >= 1.0 {
                    xi += 1.0;
                    xf -= 1.0;
                }
                if yf >= 1.0 {
                    yi += 1.0;
                    yf -= 1.0;
                }
                if zf >= 1.0 {
                    zi += 1.0;
                    zf -= 1.0;
                }
            }
            c.set(5, r);
        }
        _ => {}
    })
}
