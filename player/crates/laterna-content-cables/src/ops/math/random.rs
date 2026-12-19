//! Ops.Math.*: random numbers (Math.random draws as in the JavaScript ops) and noise.

use crate::engine::{Builder, Dir, Engine, Kind, MAX_ELEMENTS, MAX_TRIES, Op, PortId, Value};
use crate::ops::Registry;
use crate::ops::boolean::BoolIn;
use crate::ops::func::P::*;
use crate::ops::func::{Cx, Ev, func};
use crate::ops::js::round_half_up;
use crate::ops::multiport::{Multi, MultiOp};

// Ops.Math.RandomNumbers -------------------------------------------------------------------------

struct RandomNumbers {
    index: PortId,
    seed: PortId,
    min: PortId,
    max: PortId,
    out: [PortId; 3],
    integer: BoolIn,
    arr: Vec<f64>,
    num_values: f64,
    /// --- math2 --- RandomNumbers_v2: integers span (max - min) + 1
    int_extra: f64,
}

pub fn random_numbers_v2(b: &mut Builder) -> Box<dyn Op> {
    random_numbers_impl(b, 1.0)
}

pub fn random_numbers(b: &mut Builder) -> Box<dyn Op> {
    random_numbers_impl(b, 0.0)
}

fn random_numbers_impl(b: &mut Builder, int_extra: f64) -> Box<dyn Op> {
    let index = b.in_float("index", 0.0);
    let seed = b.in_float("random seed", 0.0);
    let min = b.in_float("Min", 0.0);
    let max = b.in_float("Max", 1.0);
    let out = [b.out_number("X"), b.out_number("Y"), b.out_number("Z")];
    let integer = BoolIn::new(b, "Integer", false);
    let s = round_half_up(b.random() * 99999.0);
    b.e.set_num(seed, s);
    let mut op = RandomNumbers { index, seed, min, max, out, integer, arr: vec![], num_values: 100.0, int_extra };
    op.init(b.e);
    Box::new(op)
}

impl RandomNumbers {
    fn init(&mut self, e: &mut Engine) {
        e.random_seed = e.num(self.seed);
        let integer = e.bool(self.integer.port);
        let (min, max) = (e.num(self.min), e.num(self.max));
        let n = e.limit("RandomNumbers", (self.num_values * 3.0).floor(), MAX_ELEMENTS);
        let len = if n.is_nan() || n == 0.0 { 300 } else { n as usize };
        self.arr.clear();
        for _ in 0..len {
            let r = e.seeded_random();
            self.arr.push(if integer { (r * ((max - min) + self.int_extra) + min).floor() } else { r * (max - min) + min });
        }
    }
    fn update(&mut self, e: &mut Engine) {
        let idx = e.num(self.index).floor();
        let idx = if idx.is_nan() { 0.0 } else { idx };
        if idx * 3.0 >= self.arr.len() as f64 && (self.arr.len() as f64) < MAX_ELEMENTS {
            self.num_values = idx + 100.0;
            self.init(e);
        }
        let idx = idx * 3.0;
        for k in 0..3 {
            let i = idx + k as f64;
            // arr[i] is undefined for negative indices
            let v = if i >= 0.0 && (i as usize) < self.arr.len() { Value::Num(self.arr[i as usize]) } else { Value::None };
            e.set(self.out[k], v);
        }
    }
}

impl Op for RandomNumbers {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.index {
            self.update(e);
            return;
        }
        if p == self.integer.port && !self.integer.changed(e) {
            return;
        }
        if p == self.integer.port || p == self.max || p == self.min || p == self.seed {
            self.init(e);
            self.update(e);
        }
    }
    fn patch_loaded(&mut self, e: &mut Engine) {
        // op.init (after all onLoaded)
        self.init(e);
        self.update(e);
    }
}

// Ops.Math.TriggerRandomNumber_v2 ----------------------------------------------------------------

struct TriggerRandomNumberV2 {
    min: PortId,
    max: PortId,
    out_trig: PortId,
    result: PortId,
    integer: BoolIn,
    no_dupe: PortId,
    /// v3 regenerates on Generate and Integer only, not on min/max changes
    v3: bool,
}

pub fn trigger_random_number_v2(b: &mut Builder) -> Box<dyn Op> {
    trigger_random_number(b, false)
}

pub fn trigger_random_number_v3(b: &mut Builder) -> Box<dyn Op> {
    trigger_random_number(b, true)
}

fn trigger_random_number(b: &mut Builder, v3: bool) -> Box<dyn Op> {
    b.in_trigger("Generate");
    let mut op = TriggerRandomNumberV2 {
        min: b.in_float("min", 0.0),
        max: b.in_float("max", 1.0),
        out_trig: b.out_trigger("next"),
        result: b.out_number("result"),
        integer: BoolIn::new(b, "Integer", false),
        no_dupe: b.in_bool("No consecutive duplicates", false),
        v3,
    };
    op.gen(b.e);
    Box::new(op)
}

impl TriggerRandomNumberV2 {
    fn rand_int(&self, e: &mut Engine) -> f64 {
        let (min, max) = (e.num(self.min), e.num(self.max));
        (e.random.next() * (max - min + 1.0) + min).floor()
    }
    fn gen(&mut self, e: &mut Engine) {
        let (min, max) = (e.num(self.min), e.num(self.max));
        let mut r = e.random.next() * (max - min) + min;
        if e.bool(self.integer.port) {
            r = self.rand_int(e);
        }
        if min != max && max > min {
            for _ in 0..MAX_TRIES {
                if !(e.bool(self.no_dupe) && r == e.num(self.result)) {
                    break;
                }
                r = self.rand_int(e);
            }
        }
        e.set_num(self.result, r);
        e.trigger(self.out_trig);
    }
}

impl Op for TriggerRandomNumberV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.integer.port && !self.integer.changed(e) {
            return;
        }
        if p == self.integer.port || (!self.v3 && (p == self.min || p == self.max)) {
            self.gen(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        self.gen(e);
    }
}

/// Ops.Math.GaussianRandomArray: Marsaglia polar method on Math.seededRandom
pub fn gaussian_random_array(b: &mut Builder) -> Box<dyn Op> {
    let (mut previous, mut y2) = (false, 0.0);
    func(b, &[F("Num", 100.0), OA("Array"), F("Deviation", 1.0), F("Random Seed", 0.0)], true, move |c, ev| {
        if !matches!(ev, Ev::Init | Ev::Change(0 | 2 | 3)) {
            return;
        }
        let sd = c.n(2);
        c.e.random_seed = c.n(3);
        let n = c.limit("GaussianRandomArray", c.n(0).floor(), MAX_ELEMENTS);
        let n = if n.is_nan() || n < 0.0 { 0 } else { n as usize };
        let mut arr = Vec::with_capacity(n);
        for _ in 0..n {
            let y1 = if previous {
                previous = false;
                y2
            } else {
                let (mut x1, mut x2, mut w);
                loop {
                    x1 = c.e.seeded_random() * 2.0 - 1.0;
                    x2 = c.e.seeded_random() * 2.0 - 1.0;
                    w = x1 * x1 + x2 * x2;
                    // (NaN: a seed that is none; JavaScript hangs here)
                    if w < 1.0 || w.is_nan() {
                        break;
                    }
                }
                w = (-2.0 * w.ln() / w).sqrt();
                y2 = x2 * w;
                previous = true;
                x1 * w
            };
            // sd || 1
            let s = if sd == 0.0 || sd.is_nan() { 1.0 } else { sd };
            arr.push(y1 * s);
        }
        c.setv(1, Value::None);
        c.set_arr(1, arr);
    })
}

// Ops.Math.PerlinNoise_v2 ----------------------------------------------------------------------------
// p5.js' noise(): 4 octaves over a 4096 table. The table is filled from Math.seededRandom when Seed changes,
// else lazily from Math.random on the first noise() call. Integer parts go through JavaScript's int32 shifts.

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
            let at = |of: f64, add: i32| p[(crate::ops::js::to_int32(of + add as f64) & SIZE) as usize];
            let (mut r, mut ampl) = (0.0, 0.5);
            for _ in 0..4 {
                let mut of = xi + (crate::ops::js::to_int32(yi).wrapping_shl(YWRAPB as u32)) as f64 + (crate::ops::js::to_int32(zi).wrapping_shl(ZWRAPB as u32)) as f64;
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
                xi = crate::ops::js::to_int32(xi).wrapping_shl(1) as f64;
                xf *= 2.0;
                yi = crate::ops::js::to_int32(yi).wrapping_shl(1) as f64;
                yf *= 2.0;
                zi = crate::ops::js::to_int32(zi).wrapping_shl(1) as f64;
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

pub fn random_counter_v4(b: &mut Builder) -> Box<dyn Op> {
    let mut v = 0.0;
    func(b, &[T("Count"), F("Step Min", 0.5), F("Step Max", 1.0), ON("Result", 0.0)], false, move |c, ev| {
        if ev == Ev::Trigger(0) {
            c.e.random_seed = 0.0;
            let r = c.e.seeded_random() * (c.n(2) - c.n(1)) + c.n(1);
            if c.e.seeded_random() > 0.5 { v += r } else { v -= r }
            c.set(3, v);
        }
    })
}

pub fn trigger_random_number_v4(b: &mut Builder) -> Box<dyn Op> {
    let ports = [T("Generate"), F("min", 0.0), F("max", 1.0), OT("next"), ON("result", 0.0), B("Integer", false), B("No consecutive duplicates", false)];
    func(b, &ports, true, |c, ev| {
        if !matches!(ev, Ev::Init | Ev::Trigger(0) | Ev::Change(5)) {
            return;
        }
        let (min, max) = (c.n(1), c.n(2));
        let rand_int = |c: &mut Cx| (c.e.random.next() * (max - min + 1.0) + min).floor();
        let mut r = c.e.random.next() * (max - min) + min;
        if c.b(5) {
            r = rand_int(c);
        }
        if min != max && max > min {
            for _ in 0..MAX_TRIES {
                if !(c.b(6) && r == c.n(4)) {
                    break;
                }
                r = rand_int(c);
            }
        }
        c.set(4, r);
        c.trig(3);
    })
}

/// Ops.Math.RandomNumbers_v4: seeded numbers on an output multi-port
pub fn random_numbers_v4(b: &mut Builder) -> Box<dyn Op> {
    let seed = b.in_float("Seed", 1.0);
    let min = b.in_float("Min", 0.0);
    let max = b.in_float("Max", 1.0);
    let m = Multi::new(b, "Random", Dir::Out, Kind::Value, 4);
    let op = MultiOp { multi: m, extra: vec![seed, min, max], outs: vec![], update: |o, e| {
        let (seed, lo, hi) = (e.num(o.extra[0]), e.num(o.extra[1]), e.num(o.extra[2]));
        let s = if seed.is_nan() { 0.0 } else { seed };
        e.random_seed = s.abs() * 571.1 + 1.0;
        for p in o.multi.ports().to_vec() {
            let v = e.seeded_random() * (hi - lo) + lo;
            e.set_num(p, v);
        }
    } };
    (op.update)(&op, b.e);
    Box::new(op)
}

pub fn random_numbers_v3(b: &mut Builder) -> Box<dyn Op> {
    let ports = [F("Seed", 1.0), F("Min", 0.0), F("Max", 1.0), ON("X", 0.0), ON("Y", 0.0), ON("Z", 0.0), ON("W", 0.0)];
    func(b, &ports, true, |c, ev| {
        if ev != Ev::Init && !ev.changed(&[0, 1, 2]) { return; }
        let (lo, hi) = (c.n(1), c.n(2));
        let seed = c.n(0);
        c.e.random_seed = (if seed.is_nan() { 0.0 } else { seed }).abs() * 571.1 + 1.0;
        for k in 0..4 {
            let r = c.e.seeded_random() * (hi - lo) + lo;
            c.set(3 + k, r);
        }
    })
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Math.GaussianRandomArray", gaussian_random_array);
    r.insert("Ops.Math.PerlinNoise_v2", perlin_noise_math_v2);
    r.insert("Ops.Math.RandomCounter_v4", random_counter_v4);
    r.insert("Ops.Math.RandomNumbers_v2", random_numbers_v2);
    r.insert("Ops.Math.RandomNumbers_v3", random_numbers_v3);
    r.insert("Ops.Math.RandomNumbers_v4", random_numbers_v4);
    r.insert("Ops.Math.RandomNumbers", random_numbers);
    r.insert("Ops.Math.TriggerRandomNumber_v2", trigger_random_number_v2);
    r.insert("Ops.Math.TriggerRandomNumber_v3", trigger_random_number_v3);
    r.insert("Ops.Math.TriggerRandomNumber_v4", trigger_random_number_v4);
}
