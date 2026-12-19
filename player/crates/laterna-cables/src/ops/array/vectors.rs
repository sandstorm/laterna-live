//! Ops.Array.*: arrays of 2, 3 or 4 numbers per element (Array3*, Array4*, packing and unpacking).

use crate::engine::{Builder, Engine, MAX_ELEMENTS, Op, PortId, Value};
use crate::ops::Registry;
use crate::ops::array::util::{groups, nums, set_array_twice};
use crate::ops::func::P::*;
use crate::ops::func::{Cx, Ev, func};
use crate::ops::js::{js_at, js_min, js_store};
use std::rc::Rc;

// Ops.Array.Array3GetNumbers ---------------------------------------------------------------------

struct Array3GetNumbers {
    arr: PortId,
    index: PortId,
    out: [PortId; 3],
}

pub fn array3_get_numbers(b: &mut Builder) -> Box<dyn Op> {
    Box::new(Array3GetNumbers {
        arr: b.in_array("Array"),
        index: b.in_float("Index", 0.0),
        out: [b.out_number("X"), b.out_number("Y"), b.out_number("Z")],
    })
}

impl Op for Array3GetNumbers {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let Value::Arr(arr) = e.get(self.arr).clone() else {
            for o in self.out {
                e.set_num(o, 0.0);
            }
            return;
        };
        // Math.min(arr.length - 3, index * 3), NaN-propagating like JavaScript
        let want = e.num(self.index) * 3.0;
        let last = arr.len() as f64 - 3.0;
        let ind = if want.is_nan() { f64::NAN } else { want.min(last) };
        for (k, o) in self.out.into_iter().enumerate() {
            let i = ind + k as f64;
            // arr[i] is undefined for fractional, negative or out of range indices
            let v = if i.fract() == 0.0 && i >= 0.0 && i < arr.len() as f64 { Value::Num(arr[i as usize]) } else { Value::None };
            e.set(o, v);
        }
    }
}

// Ops.Array.TransformArray3 (legacy) -----------------------------------------------------------------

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

// Ops.Array.Array3 -------------------------------------------------------------------------------

struct Array3 {
    num: PortId,
    xyz: [PortId; 3],
    arr: PortId,
    total: PortId,
    len: PortId,
}

pub fn array3(b: &mut Builder) -> Box<dyn Op> {
    let num = b.in_float("Num Triplets", 100.0);
    let xyz = [b.in_float("X", 0.0), b.in_float("Y", 0.0), b.in_float("Z", 0.0)];
    let arr = b.out_array("Array");
    let total = b.out_number("Total points");
    let len = b.out_number("Array length");
    let mut op = Array3 { num, xyz, arr, total, len };
    op.update(b.e);
    Box::new(op)
}

impl Array3 {
    fn update(&mut self, e: &mut Engine) {
        let num = e.limit("Array3", (e.num(self.num) * 3.0).floor().max(0.0), MAX_ELEMENTS);
        let [x, y, z] = self.xyz.map(|p| e.num(p));
        // the loop writes whole triplets, so a count that is not a multiple of 3 grows the array
        let n = num as usize;
        let mut arr = Vec::with_capacity(n + 2);
        let mut i = 0;
        while i < n {
            arr.extend([x, y, z]);
            i += 3;
        }
        e.set(self.arr, Value::Arr(Rc::new(arr)));
        e.set(self.total, Value::Num(num / 3.0));
        e.set(self.len, Value::Num(num));
    }
}

impl Op for Array3 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        self.update(e);
    }
}

// Ops.Array.ArrayPack3 ---------------------------------------------------------------------------

struct ArrayPack3 {
    exe: PortId,
    arrs: [PortId; 3],
    next: PortId,
    out: PortId,
    num: PortId,
    len: PortId,
    needs_calc: bool,
    /// emptyArray: grows, never shrinks
    empty_len: usize,
}

pub fn array_pack3(b: &mut Builder) -> Box<dyn Op> {
    let exe = b.in_trigger("Trigger in");
    let arrs = [b.in_array("Array 1"), b.in_array("Array 2"), b.in_array("Array 3")];
    let next = b.out_trigger("Trigger out");
    let out = b.out_array("Array out");
    let num = b.out_number("Num Points");
    let len = b.out_number("Array length");
    Box::new(ArrayPack3 { exe, arrs, next, out, num, len, needs_calc: true, empty_len: 0 })
}

impl Op for ArrayPack3 {
    fn changed(&mut self, _e: &mut Engine, _p: PortId) {
        self.needs_calc = true;
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p != self.exe {
            return;
        }
        let get = |e: &Engine, p: PortId| match e.get(p) {
            Value::Arr(a) => Some(a.clone()),
            _ => None,
        };
        let mut a = self.arrs.map(|p| get(e, p));
        if a.iter().all(|x| x.is_none()) {
            e.set(self.out, Value::None);
            e.set_num(self.num, 0.0);
            return;
        }
        if self.needs_calc {
            if a.iter().any(|x| x.is_none()) {
                let arrlen = a.iter().flatten().next().map_or(0, |x| x.len());
                if self.empty_len != arrlen {
                    self.empty_len = self.empty_len.max(arrlen);
                }
                let empty = Rc::new(vec![0.0; self.empty_len]);
                for x in a.iter_mut() {
                    if x.is_none() {
                        *x = Some(empty.clone());
                    }
                }
            }
            let [a1, a2, a3] = a.map(|x| x.unwrap());
            if a1.len() != a2.len() || a2.len() != a3.len() {
                return; // "Arrays do not have the same length !"
            }
            let mut arr = Vec::with_capacity(a1.len() * 3);
            for i in 0..a1.len() {
                arr.extend([a1[i], a2[i], a3[i]]);
            }
            self.needs_calc = false;
            let n = arr.len();
            e.set(self.out, Value::Arr(Rc::new(arr)));
            e.set_num(self.num, n as f64 / 3.0);
            e.set_num(self.len, n as f64);
        }
        e.trigger(self.next);
    }
}

// Ops.Array.ArrayUnpack3 -------------------------------------------------------------------------

struct ArrayUnpack3 {
    input: PortId,
    outs: [PortId; 3],
    len: PortId,
    showing_error: bool,
}

pub fn array_unpack3(b: &mut Builder) -> Box<dyn Op> {
    let input = b.in_array("Array in xyz");
    let outs = [b.out_array("Array 1 out"), b.out_array("Array 2 out"), b.out_array("Array 3 out")];
    let len = b.out_number("Array lengths");
    Box::new(ArrayUnpack3 { input, outs, len, showing_error: false })
}

impl Op for ArrayUnpack3 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let Value::Arr(a) = e.get(self.input).clone() else {
            e.set(self.outs[0], Value::None);
            return;
        };
        if a.len() % 3 != 0 {
            if !self.showing_error {
                e.set_num(self.len, 0.0);
                self.showing_error = true;
            }
            return;
        }
        self.showing_error = false;
        for k in 0..3 {
            let v: Vec<f64> = a.iter().skip(k).step_by(3).copied().collect();
            e.set(self.outs[k], Value::Arr(Rc::new(v)));
        }
        e.set_num(self.len, (a.len() / 3) as f64);
    }
}

/// Ops.Array.ArrayPack4
struct ArrayPack4 {
    ins: [PortId; 4],
    trigger: PortId,
    out: PortId,
    len: PortId,
    needs_calc: bool,
}

pub fn array_pack4(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Trigger in");
    let ins = ["Array 1", "Array 2", "Array 3", "Array 4"].map(|n| b.in_array(n));
    let trigger = b.out_trigger("Trigger out");
    let out = b.out_array("Array out");
    let len = b.out_number("Array length");
    Box::new(ArrayPack4 { ins, trigger, out, len, needs_calc: true })
}

impl Op for ArrayPack4 {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if self.ins.contains(&p) {
            self.needs_calc = true;
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let a: Vec<Option<Rc<Vec<f64>>>> = self.ins.iter().map(|p| if let Value::Arr(a) = e.get(*p) { Some(a.clone()) } else { None }).collect();
        if a.iter().all(|x| x.is_none()) {
            e.set(self.out, Value::None);
            return;
        }
        if self.needs_calc {
            let n = a.iter().flatten().next().map(|x| x.len()).unwrap();
            let empty = Rc::new(vec![0.0; n]);
            let a: Vec<Rc<Vec<f64>>> = a.into_iter().map(|x| x.unwrap_or_else(|| empty.clone())).collect();
            if a.iter().any(|x| x.len() != a[0].len()) {
                e.set_num(self.len, 0.0);
                return;
            }
            // arr.length = array1.length, then four entries per index (the array grows to 4x)
            let mut r = vec![0.0; a[0].len() * 4];
            for i in 0..a[0].len() {
                for k in 0..4 {
                    r[i * 4 + k] = a[k][i];
                }
            }
            let l = r.len();
            self.needs_calc = false;
            e.set(self.out, Value::Arr(Rc::new(r)));
            e.set_num(self.len, l as f64);
        }
        e.trigger(self.trigger);
    }
}

/// Ops.Array.Array3Iterator
pub fn array3_iterator(b: &mut Builder) -> Box<dyn Op> {
    let mut vstep = 3.0;
    let ports = [T("Execute"), A("Array"), F("Step", 0.0), OT("Trigger"), ON("Index", 0.0), ON("Value 1", 0.0), ON("Value 2", 0.0), ON("Value 3", 0.0)];
    func(b, &ports, true, move |c, ev| match ev {
        Ev::Init | Ev::Change(2) => {
            let s = c.n(2);
            let s = if s == 0.0 || s.is_nan() { 1.0 } else { s };
            vstep = 3.0 * s.max(1.0);
        }
        Ev::Trigger(0) => {
            let ar = c.arr(1).unwrap_or_default();
            let mut i = 0.0;
            let mut count = 0.0;
            while i < ar.len() as f64 {
                // ar[i + k] with a fractional i is undefined
                let at = |k: f64| if (i + k).fract() == 0.0 { ar.get((i + k) as usize).copied().unwrap_or(f64::NAN) } else { f64::NAN };
                c.set(4, count);
                let (x, y, z) = (at(0.0), at(1.0), at(2.0));
                c.set(5, x);
                c.set(6, y);
                c.set(7, z);
                c.trig(3);
                count += 1.0;
                i += vstep;
            }
        }
        _ => {}
    })
}

/// Ops.Array.Array1To3 (legacy): [i, v, 0] per value
pub fn array1_to3(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array1x"), OA("Array3x"), ON("Total points", 0.0), ON("Array length", 0.0)], false, |c, ev| {
        if ev != Ev::Change(0) {
            return;
        }
        let Some(a) = c.arr(0) else {
            c.setv(1, Value::None);
            c.set(2, 0.0);
            c.set(3, 0.0);
            return;
        };
        let r: Vec<f64> = a.iter().enumerate().flat_map(|(i, v)| [i as f64, *v, 0.0]).collect();
        let l = r.len() as f64;
        c.setv(1, Value::None);
        c.set_arr(1, r);
        c.set(2, l / 3.0);
        c.set(3, l);
    })
}

/// Ops.Array.ArrayPack2
pub fn array_pack2(b: &mut Builder) -> Box<dyn Op> {
    let mut needs = true;
    let mut arr: Vec<f64> = vec![];
    func(b, &[T("Trigger in"), A("Array 1"), A("Array 2"), OT("Trigger out"), OA("Array out"), ON("Array length", 0.0)], false, move |c, ev| match ev {
        Ev::Change(1 | 2) => needs = true,
        Ev::Trigger(0) => {
            let (a1, a2) = (c.arr(1), c.arr(2));
            if a1.is_none() && a2.is_none() {
                c.setv(4, Value::None);
                return;
            }
            if needs {
                let n = a1.as_ref().or(a2.as_ref()).map_or(0, |a| a.len());
                let zeros = vec![0.0; n];
                let a1: Vec<f64> = a1.map_or_else(|| zeros.clone(), |a| a.to_vec());
                let a2: Vec<f64> = a2.map_or(zeros, |a| a.to_vec());
                if a1.len() != a2.len() {
                    return;
                }
                // arr.length = array1.length, then written up to 2 * length
                arr.resize(a1.len(), 0.0);
                for i in 0..a1.len() {
                    if i * 2 + 1 >= arr.len() {
                        arr.resize(i * 2 + 2, 0.0);
                    }
                    arr[i * 2] = a1[i];
                    arr[i * 2 + 1] = a2[i];
                }
                needs = false;
                let l = arr.len() as f64;
                c.set_arr(4, arr.clone());
                c.set(5, l);
            }
            c.trig(3);
        }
        _ => {}
    })
}

// Ops.Array.Array1toX_v2 -----------------------------------------------------------------------------

pub fn array1_to_x_v2(b: &mut Builder) -> Box<dyn Op> {
    let ports = [
        A("Array1x"), S("Format", "ABC"), S("A", "Input"), S("B", "0-1"), S("C", "0"), S("D", "0"),
        OA("Array3x"), ON("Total points", 0.0), ON("Array length", 0.0),
    ];
    // the op keeps one array and fills it in place: values of a longer earlier input stay where nothing overwrites
    let mut arr: Vec<f64> = vec![];
    func(b, &ports, false, move |c, ev| {
        if !matches!(ev, Ev::Change(_)) {
            return;
        }
        let Some(input) = c.arr(0) else {
            c.setv(6, Value::None);
            c.set(7, 0.0);
            c.set(8, 0.0);
            return;
        };
        let stride = c.s(1).encode_utf16().count().max(1);
        let num = input.len() * stride;
        arr.resize(num, f64::NAN);
        for (axis, port) in [2, 3, 4, 5].into_iter().enumerate() {
            if stride < 2 || (axis == 2 && stride < 3) || (axis == 3 && stride < 4) {
                continue;
            }
            let meth = c.s(port);
            let mut i = 0;
            while i < num {
                let k = i / stride;
                let v = match meth.as_str() {
                    "0" => 0.0,
                    "1" => 1.0,
                    "0-1" => i as f64 / num as f64,
                    "-1-1" => i as f64 / num as f64 * 2.0 - 1.0,
                    "Input" => input[k],
                    "index" => k as f64,
                    _ => {
                        i += stride;
                        continue;
                    }
                };
                arr[i + axis] = v;
                i += stride;
            }
        }
        c.set_arr(6, arr.clone());
        c.set(7, (num / stride) as f64);
        c.set(8, num as f64);
    })
}

pub fn set_numbers_array3(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("exe"), A("array"), F("index", 0.0), F("Value 1", 0.0), F("Value 2", 0.0), F("Value 3", 0.0), OA("values")], false, |c, ev| {
        if ev != Ev::Trigger(0) {
            return;
        }
        let Some(a) = nums(c, 1) else { return };
        let mut v = a.to_vec();
        let idx = 3.0 * c.n(2).floor().abs();
        for k in 0..3 {
            js_store(&mut v, idx + k as f64, c.n(3 + k));
        }
        c.setv(6, Value::None);
        c.set_arr(6, v);
    })
}

pub fn array3_to_2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array3x"), OA("Array2x")], false, |c, ev| {
        if !ev.changed(&[0]) {
            return;
        }
        let Some(a) = nums(c, 0) else { return };
        if a.len() % 3 != 0 {
            return;
        }
        let out = a.chunks(3).flat_map(|t| [t[0], t[1]]).collect();
        c.setv(1, Value::None);
        c.set_arr(1, out);
    })
}

pub fn reverse_array3(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), OA("Reversed Array")], true, |c, ev| match ev {
        Ev::Init => c.set_arr(1, vec![]),
        Ev::Change(0) => {
            let a = nums(c, 0).unwrap_or_default();
            let out = if a.len() >= 3 { a[..a.len() / 3 * 3].chunks(3).rev().flatten().copied().collect() } else { vec![] };
            c.set_arr(1, out);
        }
        _ => {}
    })
}

pub fn array4_to_array3(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), OA("Result"), ON("Array length", 0.0)], false, |c, ev| {
        if !ev.changed(&[0]) { return; }
        let Some(a) = nums(c, 0) else {
            c.set_arr(1, vec![]);
            return c.set(2, 0.0);
        };
        let out: Vec<f64> = groups(&a, 4).flat_map(|g| [g[0], g[1], g[2]]).collect();
        let n = out.len();
        c.setv(1, Value::None);
        c.set_arr(1, out);
        c.set(2, n as f64);
    })
}

pub fn array3_multiply(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array3x"), F("Mul X", 1.0), F("Mul Y", 1.0), F("Mul Z", 1.0), OA("Result")], false, |c, ev| {
        if !ev.changed(&[0, 1, 2, 3]) { return; }
        match nums(c, 0) {
            Some(a) => {
                let m = [c.n(1), c.n(2), c.n(3)];
                c.set_arr(4, groups(&a, 3).flat_map(|g| [g[0] * m[0], g[1] * m[1], g[2] * m[2]]).collect());
            }
            None => c.setv(4, Value::None),
        }
    })
}

pub fn array4_get_numbers(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), F("Index", 0.0), ON("X", 0.0), ON("Y", 0.0), ON("Z", 0.0), ON("W", 0.0)], false, |c, ev| {
        if !ev.changed(&[0, 1]) { return; }
        let Some(a) = nums(c, 0) else {
            for k in 0..4 { c.set(2 + k, 0.0); }
            return;
        };
        let ind = js_min(a.len() as f64 - 4.0, c.n(1) * 4.0);
        if a.len() as f64 > ind + 3.0 {
            for k in 0..4 {
                match js_at(&a, ind + k as f64) {
                    Some(v) => c.set(2 + k, v),
                    None => c.setv(2 + k, Value::None),
                }
            }
        }
    })
}

/// arr[i] as JavaScript arithmetic sees it: undefined -> NaN
fn at_nan(a: &[f64], i: f64) -> f64 {
    js_at(a, i).unwrap_or(f64::NAN)
}

/// a JavaScript number output set to arr[i]: undefined is null
fn set_at(c: &mut Cx, port: usize, a: &[f64], i: f64) {
    match js_at(a, i) {
        Some(v) => c.set(port, v),
        None => c.setv(port, Value::None),
    }
}

pub fn array4(b: &mut Builder) -> Box<dyn Op> {
    let ports = [F("Num Quadruplets", 100.0), F("X", 1.0), F("Y", 1.0), F("Z", 1.0), F("W", 1.0), OA("Array"), ON("Total Quadruplets", 0.0), ON("Array length", 0.0)];
    func(b, &ports, true, |c, ev| {
        if ev != Ev::Init && !ev.changed(&[0, 1, 2, 3, 4]) { return; }
        let num = c.limit("Array4", (c.n(0) * 4.0).floor().max(0.0), MAX_ELEMENTS);
        let q = [c.n(1), c.n(2), c.n(3), c.n(4)];
        // the loop writes whole quadruplets: a count that is not a multiple of 4 grows to one
        let out: Vec<f64> = (0..(num as usize).div_ceil(4)).flat_map(|_| q).collect();
        c.set_arr(5, out);
        c.set(6, num / 4.0);
        c.set(7, num);
    })
}

pub fn array_pack3_simple(b: &mut Builder) -> Box<dyn Op> {
    let ports = [A("Array 1"), A("Array 2"), A("Array 3"), OA("Array out"), ON("Num Points", 0.0), ON("Array length", 0.0)];
    func(b, &ports, false, |c, ev| {
        if !ev.changed(&[0, 1, 2]) { return; }
        let arrs = [nums(c, 0), nums(c, 1), nums(c, 2)];
        if arrs.iter().all(|a| a.is_none()) {
            c.setv(3, Value::None);
            return c.set(4, 0.0);
        }
        let len = arrs.iter().flatten().next().map_or(0, |a| a.len());
        let zeros = Rc::new(vec![0.0; len]);
        let [a1, a2, a3] = arrs.map(|a| a.unwrap_or_else(|| zeros.clone()));
        if a1.len() != a2.len() || a2.len() != a3.len() { return; }
        let out: Vec<f64> = (0..a1.len()).flat_map(|i| [a1[i], a2[i], a3[i]]).collect();
        let n = out.len();
        c.set_arr(3, out);
        c.set(4, n as f64 / 3.0);
        c.set(5, n as f64);
    })
}

pub fn array2_to_3(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array2x"), OA("Array3x"), ON("Total points", 0.0), ON("Array length", 0.0)], false, |c, ev| {
        if !ev.changed(&[0]) { return; }
        let Some(a) = nums(c, 0) else { return c.setv(1, Value::None) };
        if a.len() % 2 != 0 {
            c.setv(1, Value::None);
            c.set(2, 0.0);
            return c.set(3, 0.0);
        }
        let out: Vec<f64> = a.chunks(2).flat_map(|p| [p[0], p[1], 0.0]).collect();
        let n = out.len();
        c.set_arr(1, out);
        c.set(2, n as f64 / 3.0);
        c.set(3, n as f64);
    })
}

pub fn array4_set_number(b: &mut Builder) -> Box<dyn Op> {
    let ports = [A("Array"), F("Index", 0.0), F("Value X", 1.0), F("Value Y", 1.0), F("Value Z", 1.0), F("Value W", 1.0), OA("Result")];
    func(b, &ports, false, |c, ev| {
        if !ev.changed(&[0, 1, 2, 3, 4, 5]) { return; }
        let Some(a) = nums(c, 0) else { return c.setv(6, Value::None) };
        let idx = c.n(1);
        let v = [c.n(2), c.n(3), c.n(4), c.n(5)];
        let out = groups(&a, 4).enumerate().flat_map(|(q, g)| if idx == q as f64 { v } else { [g[0], g[1], g[2], g[3]] }).collect();
        c.set_arr(6, out);
    })
}

pub fn interpolate_numbers_array3(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Index Position", 0.0), A("Array"), ON("X", 0.0), ON("Y", 0.0), ON("Z", 0.0)], false, |c, ev| {
        if !ev.changed(&[0, 1]) { return; }
        let pos = c.n(0);
        let Some(a) = nums(c, 1) else { return };
        if pos < 0.0 { return; }
        let len = a.len() as f64;
        let max_idx = (len / 3.0 - 1.0).floor();
        if pos.floor() == max_idx {
            for k in 0..3 { set_at(c, 2 + k, &a, len - 3.0 + k as f64); }
            return;
        }
        let fr = pos - pos.floor();
        let i = (pos.floor() * 3.0) % len;
        for k in 0..3 {
            let (v, v2) = (at_nan(&a, i + k as f64), at_nan(&a, i + 3.0 + k as f64));
            c.set(2 + k, v + (v2 - v) * fr);
        }
    })
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Array.Array1To3", array1_to3);
    r.insert("Ops.Array.Array1toX_v2", array1_to_x_v2);
    r.insert("Ops.Array.Array2To3", array2_to_3);
    r.insert("Ops.Array.Array3", array3);
    r.insert("Ops.Array.Array3GetNumbers", array3_get_numbers);
    r.insert("Ops.Array.Array3Iterator", array3_iterator);
    r.insert("Ops.Array.Array3Multiply", array3_multiply);
    r.insert("Ops.Array.Array3To2", array3_to_2);
    r.insert("Ops.Array.Array4", array4);
    r.insert("Ops.Array.Array4GetNumbers", array4_get_numbers);
    r.insert("Ops.Array.Array4SetNumber", array4_set_number);
    r.insert("Ops.Array.Array4toArray3", array4_to_array3);
    r.insert("Ops.Array.ArrayPack2", array_pack2);
    r.insert("Ops.Array.ArrayPack3", array_pack3);
    r.insert("Ops.Array.ArrayPack3Simple", array_pack3_simple);
    r.insert("Ops.Array.ArrayPack4", array_pack4);
    r.insert("Ops.Array.ArrayUnpack3", array_unpack3);
    r.insert("Ops.Array.InterpolateNumbersArray3", interpolate_numbers_array3);
    r.insert("Ops.Array.IteratorArray3", array3_iterator);
    r.insert("Ops.Array.ReverseArray3", reverse_array3);
    r.insert("Ops.Array.SetNumbersArray3", set_numbers_array3);
    r.insert("Ops.Array.TransformArray3", transform_array3);
}
