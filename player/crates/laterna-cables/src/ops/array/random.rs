//! Ops.Array.*: random arrays and random selections (Math.random draws as in the JavaScript ops).

use crate::engine::{Builder, Engine, MAX_ELEMENTS, Op, PortId, Value};
use crate::ops::Registry;
use crate::ops::array::util::set_array_twice;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use std::rc::Rc;

// Ops.Array.RandomNumbersArray_v4 ----------------------------------------------------------------

const MODES: [&str; 4] = ["A", "AB", "ABC", "ABCD"];

struct RandomNumbersArrayV4 {
    num_values: PortId,
    mode: PortId,
    seed: PortId,
    integer: PortId,
    closed: PortId,
    out: PortId,
    out_chunks: PortId,
    out_length: PortId,
    /// [min, max] per component A..D
    ranges: [[PortId; 2]; 4],
}

pub fn random_numbers_array_v4(b: &mut Builder) -> Box<dyn Op> {
    let mut op = RandomNumbersArrayV4 {
        num_values: b.in_float("Num Values", 100.0),
        mode: b.in_string("Mode", "A"),
        seed: b.in_float("Random Seed ", 0.0),
        integer: b.in_bool("Integer", false),
        closed: b.in_bool("Last == First", false),
        out: b.out_array("Array Out"),
        out_chunks: b.out_number("Chunks Amount"),
        out_length: b.out_number("Array length"),
        ranges: [[0; 2]; 4],
    };
    for (i, l) in ["A", "B", "C", "D"].iter().enumerate() {
        op.ranges[i] = [b.in_float(&format!("Min {l}"), -1.0), b.in_float(&format!("Max {l}"), 1.0)];
    }
    op.init(b.e);
    Box::new(op)
}

impl RandomNumbersArrayV4 {
    fn init(&mut self, e: &mut Engine) {
        let mode = e.get(self.mode).as_str();
        // modes.indexOf(mode) + 1; an unknown mode gives dimension 0
        let dimension = MODES.iter().position(|m| *m == mode).map_or(0, |i| i + 1);
        let n = e.limit("RandomNumbersArray", e.num(self.num_values).abs().floor(), MAX_ELEMENTS / 4.0);
        e.random_seed = e.num(self.seed);

        let length = if n.is_finite() && n > 0.0 { n as usize * dimension } else { 0 };
        let integer = e.bool(self.integer);
        let min_max: Vec<(f64, f64)> = self.ranges[..dimension].iter().map(|[min, max]| (e.num(*min), e.num(*max))).collect();

        let mut arr = Vec::with_capacity(length);
        for _ in 0..length / dimension.max(1) {
            for &(min, max) in &min_max {
                let r = e.seeded_random();
                arr.push(if integer { (r * ((max + 1.0) - min) + min).floor() } else { r * (max - min) + min });
            }
        }

        // copied literally, including the hard-coded 3: arr[arr.length - 3 + i] = arr[i]
        if e.bool(self.closed) && arr.len() > dimension {
            for i in 0..dimension {
                let idx = arr.len() as isize - 3 + i as isize;
                if idx < 0 {
                    continue; // a negative index sets a property, not an element
                }
                let idx = idx as usize;
                if idx < arr.len() {
                    arr[idx] = arr[i];
                } else {
                    arr.push(arr[i]); // idx == length: the array grows by one
                }
            }
        }

        let len = arr.len() as f64;
        e.set(self.out, Value::Arr(Rc::new(arr)));
        e.set_num(self.out_chunks, len / dimension as f64);
        e.set_num(self.out_length, len);
    }
}

impl Op for RandomNumbersArrayV4 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        self.init(e); // every in port calls init
    }
}

// Ops.Array.RandomNumbersArray3 / RandomNumbersArray3_v2 (legacy) ------------------------------------

struct RandomNumbersArray3 {
    num_values: PortId,
    min: PortId,
    max: PortId,
    seed: PortId,
    closed: PortId,
    integer: PortId,
    values: PortId,
    out_total: PortId,
    out_length: PortId,
    v2: bool,
}

fn random_numbers_array3_new(b: &mut Builder, v2: bool) -> Box<dyn Op> {
    let mut op = RandomNumbersArray3 {
        num_values: b.in_float("numValues", 100.0),
        min: b.in_float("Min", -1.0),
        max: b.in_float("Max", 1.0),
        seed: b.in_float("random seed", 0.0),
        closed: b.in_bool("Last == First", false),
        integer: b.in_bool("Integer", false),
        values: b.out_array("values"),
        out_total: b.out_number("Total points"),
        out_length: b.out_number("Array length"),
        v2,
    };
    op.init(b.e);
    Box::new(op)
}

pub fn random_numbers_array3(b: &mut Builder) -> Box<dyn Op> {
    random_numbers_array3_new(b, false)
}

pub fn random_numbers_array3_v2(b: &mut Builder) -> Box<dyn Op> {
    random_numbers_array3_new(b, true)
}

impl RandomNumbersArray3 {
    fn init(&mut self, e: &mut Engine) {
        e.random_seed = e.num(self.seed);
        let integer = e.bool(self.integer);
        let len = (3.0 * e.num(self.num_values)).abs().floor();
        if !len.is_finite() {
            return; // arr.length = NaN throws in JavaScript
        }
        let len = e.limit("RandomNumbersArray3", len, MAX_ELEMENTS);
        let len = len as usize;
        if self.v2 && len == 0 {
            e.set(self.values, Value::None);
            e.set_num(self.out_total, 0.0);
            e.set_num(self.out_length, 0.0);
            return;
        }
        let (min, max) = (e.num(self.min), e.num(self.max));
        // triples are written while i < length, so a length that is no multiple of 3 grows the array
        let mut arr = Vec::with_capacity(len + 2);
        for _ in (0..len).step_by(3) {
            for _ in 0..3 {
                let r = e.seeded_random();
                arr.push(match (integer, self.v2) {
                    (false, _) => r * (max - min) + min,
                    (true, false) => (r * (max - min) + min).floor(),
                    (true, true) => (r * ((max - min) + 1.0) + min).floor(),
                });
            }
        }
        if e.bool(self.closed) && len > 3 {
            for i in 0..3 {
                arr[len - 3 + i] = arr[i];
            }
        }
        set_array_twice(e, self.values, Value::Arr(Rc::new(arr)));
        e.set_num(self.out_total, len as f64 / 3.0);
        e.set_num(self.out_length, len as f64);
    }
}

impl Op for RandomNumbersArray3 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        self.init(e);
    }
    fn link_changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.values {
            self.init(e); // values.onLinkChanged = init
        }
    }
}

/// CABLES.shuffleArray (Math.seededRandom, from the end)
fn shuffle(e: &mut Engine, a: &mut [f64]) {
    for i in (1..a.len()).rev() {
        let j = (e.seeded_random() * (i + 1) as f64).floor() as usize;
        a.swap(i, j);
    }
}

/// Ops.Array.ArrayRandomSelection (shuffles with the current seed, then sets the new one)
pub fn array_random_selection(b: &mut Builder) -> Box<dyn Op> {
    let mut arr: Vec<f64> = vec![];
    func(b, &[A("Array"), F("Elements", 10.0), F("Seed", 1.0), OA("Result"), ON("Array length", 0.0)], false, move |c, ev| {
        if !matches!(ev, Ev::Change(0..=2)) {
            return;
        }
        let num = c.n(1);
        let Some(old) = c.arr(0).filter(|_| !(num.floor() < 0.0)) else {
            c.setv(3, Value::None);
            c.set(4, 0.0);
            return;
        };
        let num = c.limit("ArrayRandomSelection", num, MAX_ELEMENTS);
        arr.resize(if num.is_nan() { 0 } else { num.floor() as usize }, f64::NAN);
        let n = arr.len().max(old.len());
        let mut nums: Vec<f64> = (0..n).map(|i| if old.is_empty() { f64::NAN } else { (i % old.len()) as f64 }).collect();
        shuffle(c.e, &mut nums);
        c.e.random_seed = c.n(2);
        let mut i = 0usize;
        while (i as f64) < num {
            let v = nums.get(i).filter(|x| !x.is_nan()).and_then(|x| old.get(*x as usize)).copied().unwrap_or(f64::NAN);
            if i < arr.len() { arr[i] = v } else { arr.push(v) }
            i += 1;
        }
        c.setv(3, Value::None);
        let l = arr.len();
        c.set_arr(3, arr.clone());
        c.set(4, l as f64);
    })
}

/// Ops.Array.Array3RandomSelection (sets the seed, then shuffles)
pub fn array3_random_selection(b: &mut Builder) -> Box<dyn Op> {
    let mut arr: Vec<f64> = vec![];
    func(b, &[A("Array"), F("Elements", 10.0), F("Seed", 1.0), OA("Result"), ON("Total points", 0.0), ON("Array length", 0.0)], false, move |c, ev| {
        if !matches!(ev, Ev::Change(0..=2)) {
            return;
        }
        let num = c.n(1);
        let Some(old) = c.arr(0).filter(|_| !(num.floor() < 0.0)) else {
            c.setv(3, Value::None);
            c.set(4, 0.0);
            c.set(5, 0.0);
            return;
        };
        let num = c.limit("Array3RandomSelection", num, MAX_ELEMENTS / 3.0);
        let len = (num * 3.0).floor();
        arr.resize(if len.is_nan() { 0 } else { len as usize }, f64::NAN);
        let points = old.len() as f64 / 3.0;
        let n = (arr.len() as f64 / 3.0).max(points);
        let mut nums = vec![];
        let mut i = 0.0;
        while i < n {
            nums.push(i % points);
            i += 1.0;
        }
        c.e.random_seed = c.n(2);
        shuffle(c.e, &mut nums);
        let mut i = 0usize;
        while (i as f64) < num {
            let idx = nums.get(i).copied().unwrap_or(f64::NAN) * 3.0;
            for k in 0..3 {
                let v = if idx.is_nan() || idx.fract() != 0.0 { f64::NAN } else { old.get(idx as usize + k).copied().unwrap_or(f64::NAN) };
                let at = i * 3 + k;
                if at < arr.len() { arr[at] = v } else { arr.resize(at, f64::NAN); arr.push(v) }
            }
            i += 1;
        }
        let l = arr.len();
        c.set_arr(3, arr.clone());
        c.set(4, l as f64 / 3.0);
        c.set(5, l as f64);
    })
}

/// Ops.Array.RandomNumbersArray_v3
pub fn random_numbers_array_v3(b: &mut Builder) -> Box<dyn Op> {
    let ports = [F("numValues", 10.0), F("Min", 0.0), F("Max", 1.0), F("random seed", 1.0), OA("values"), ON("Array length", 0.0), B("Integer", false)];
    func(b, &ports, true, |c, ev| {
        if !matches!(ev, Ev::Init | Ev::Change(0..=3 | 6) | Ev::Link(4)) {
            return;
        }
        c.e.random_seed = c.n(3);
        let int = c.b(6);
        // Math.abs(parseInt(numValues || 0))
        let nv = c.n(0);
        let n = if nv.is_nan() || nv == 0.0 { 0 } else { nv.trunc().abs() as usize };
        let (lo, hi) = (c.n(1), c.n(2));
        if n == 0 {
            c.setv(4, Value::None);
            c.set(5, 0.0);
            return;
        }
        let arr: Vec<f64> = (0..n)
            .map(|_| {
                let r = c.e.seeded_random();
                if int { (r * ((hi - lo) + 1.0) + lo).floor() } else { r * (hi - lo) + lo }
            })
            .collect();
        c.setv(4, Value::None);
        c.set_arr(4, arr);
        c.set(5, n as f64);
    })
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Array.Array3RandomSelection", array3_random_selection);
    r.insert("Ops.Array.ArrayRandomSelection", array_random_selection);
    r.insert("Ops.Array.RandomNumbersArray_v3", random_numbers_array_v3);
    r.insert("Ops.Array.RandomNumbersArray_v4", random_numbers_array_v4);
    r.insert("Ops.Array.RandomNumbersArray3_v2", random_numbers_array3_v2);
    r.insert("Ops.Array.RandomNumbersArray3", random_numbers_array3);
}
