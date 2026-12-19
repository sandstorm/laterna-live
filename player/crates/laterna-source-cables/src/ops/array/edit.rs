//! Ops.Array.*: copying, cutting, merging, reordering, filtering and switching arrays.

use crate::engine::{Builder, Dir, Engine, Kind, Op, PortId, Value};
use crate::ops::Registry;
use crate::ops::array::util::{nums, StrArray};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::js::{js_at, js_min_signed_zero, js_number_to_string};
use crate::ops::multiport::{Multi, multi_op, switch_op, switch_update};
use std::rc::Rc;

pub fn copy_array_simple(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Input"), OA("Result")], true, |c, ev| match ev {
        Ev::Init => c.set_arr(1, vec![]),
        Ev::Change(0) => {
            let v = c.v(0);
            if v.truthy() {
                c.setv(1, v);
            }
        }
        _ => {}
    })
}

pub fn array_reverse(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Input"), B("Active", true), OA("Result")], false, |c, ev| {
        if ev.changed(&[0, 1]) {
            if let Some(a) = nums(c, 0) {
                let mut v = a.to_vec();
                if c.b(1) {
                    v.reverse();
                }
                c.set_arr(2, v);
            }
        }
    })
}

pub fn flatten_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), OA("Result")], false, |c, ev| {
        if ev.changed(&[0]) {
            c.setv(1, Value::None);
            if let Some(a) = nums(c, 0) {
                c.set_arr(1, a.to_vec());
            }
        }
    })
}

pub fn array_remove_falsy(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), B("Remove Falsy", true), OA("Result Array")], false, |c, ev| {
        if ev.changed(&[0, 1]) {
            let a = nums(c, 0).unwrap_or_default();
            let rm = c.b(1);
            c.set_arr(2, a.iter().copied().filter(|x| !rm || (*x != 0.0 && !x.is_nan())).collect());
        }
    })
}

pub fn filter_valid_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), B("Invalid when length is 0", true), OA("Last Valid Array"), ON("Is Valid", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1]) {
            let v = c.v(0);
            let ok = match &v {
                Value::Arr(a) => !a.is_empty(),
                Value::Obj(o) => o.downcast_ref::<StrArray>().is_some_and(|s| !s.0.is_empty()),
                _ => false,
            };
            if ok {
                c.setv(2, v);
            }
            c.set_bool(3, ok);
        }
    })
}

pub fn interpolate_numbers_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Index Position", 0.0), A("Array"), ON("result", 0.0)], false, |c, ev| {
        if !ev.changed(&[0, 1]) {
            return;
        }
        let pos = c.n(0);
        let i = pos.floor();
        let fr = pos - i;
        let Some(a) = nums(c, 1) else { return };
        if i < 0.0 {
            return;
        }
        let i = i as usize;
        if i + 1 >= a.len() {
            match a.last() {
                Some(v) => c.set(2, *v),
                None => c.setv(2, Value::None),
            }
            return;
        }
        let x = a[i] + (a[i + 1] - a[i]) * fr;
        c.set(2, x);
    })
}

/// Array.prototype.slice(start, end) indices
fn js_slice(a: &[f64], start: f64, end: Option<f64>) -> Vec<f64> {
    let len = a.len() as f64;
    let rel = |x: f64| -> usize {
        let x = if x.is_nan() { 0.0 } else { x.trunc() };
        (if x < 0.0 { (len + x).max(0.0) } else { x.min(len) }) as usize
    };
    let (s, e) = (rel(start), end.map_or(a.len(), rel));
    if s >= e { vec![] } else { a[s..e].to_vec() }
}

pub fn array_merge_v3(b: &mut Builder) -> Box<dyn Op> {
    let ports = [A("Array 0"), A("Array 1"), A("Array 2"), A("Array 3"), A("Array 4"), A("Array 5"), A("Array 6"), A("Array 7"), OA("Result"), ON("Array length", 0.0)];
    func(b, &ports, false, |c, ev| {
        if !ev.changed(&[0, 1, 2, 3, 4, 5, 6, 7]) { return; }
        let out: Vec<f64> = (0..8).filter_map(|i| nums(c, i)).flat_map(|a| a.to_vec()).collect();
        let n = out.len();
        c.set_arr(8, out);
        c.set(9, n as f64);
    })
}

pub fn rotate_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array in"), F("Rotate amount", 0.0), OA("ArrayOut")], true, |c, ev| match ev {
        Ev::Init => c.set_arr(2, vec![]),
        Ev::Change(0 | 1) => {
            let Some(a) = nums(c, 0) else { return };
            let n = -c.n(1) % a.len() as f64;
            let mut out = js_slice(&a, n, None);
            out.extend(js_slice(&a, 0.0, Some(n)));
            c.setv(2, Value::None);
            c.set_arr(2, out);
        }
        _ => {}
    })
}

pub fn cut_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Source Array"), F("Remove from Start", 0.0), F("Remove From End", 0.0), OA("Cut Array"), ON("Array Length", 0.0)], false, |c, ev| {
        if !ev.changed(&[0, 1, 2]) { return; }
        let Some(a) = nums(c, 0) else {
            c.setv(3, Value::None);
            return c.set(4, 0.0);
        };
        let (start, end) = (c.n(1).max(0.0), c.n(2).max(0.0));
        let mut out = vec![];
        let mut i = start;
        while i < a.len() as f64 - end {
            out.push(js_at(&a, i).unwrap_or(f64::NAN));
            i += 1.0;
        }
        let n = out.len();
        c.setv(3, Value::None);
        c.set_arr(3, out);
        c.set(4, n as f64);
    })
}

pub fn copy_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("Exec"), A("Array"), T("Reset"), A("Default"), OA("Result")], false, |c, ev| match ev {
        Ev::Trigger(2) | Ev::Change(3) => match nums(c, 3) {
            Some(a) => c.set_arr(4, a.to_vec()),
            None => c.setv(4, Value::None),
        },
        Ev::Trigger(0) => {
            if let Some(a) = nums(c, 1).filter(|a| !a.is_empty()) {
                c.set_arr(4, a.to_vec());
            }
        }
        _ => {}
    })
}

pub fn crop_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Source Array"), F("Start Index", 0.0), F("New Length", 20.0), OA("Cropped Array"), ON("Array length", 0.0)], false, |c, ev| {
        if !ev.changed(&[0, 1, 2]) { return; }
        let Some(a) = nums(c, 0) else {
            c.setv(3, Value::None);
            return c.set(4, 0.0);
        };
        let mut len = c.n(2).trunc(); // parseInt
        let start = c.n(1).abs().floor();
        let n = a.len() as f64;
        if start + len >= n { len = n - start; }
        if start + len <= n {
            let out = js_slice(&a, start, Some(start + len));
            let l = out.len();
            c.set_arr(3, out);
            c.set(4, l as f64);
        }
    })
}

pub fn gate_array_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array in"), B("Pass Through", true), S("When False", "keep last array"), OA("Array Out")], false, |c, ev| {
        if !ev.changed(&[0, 1, 2]) { return; }
        if c.b(1) {
            match nums(c, 0) {
                Some(a) => c.set_arr(3, a.to_vec()),
                None => c.setv(3, Value::None),
            }
        } else if c.s(2) == "null" {
            c.setv(3, Value::None);
        }
    })
}

/// Ops.Array.ArrayUnique: first occurrences by String(value) (X) or joined pairs / triplets
pub fn array_unique(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("array"), S("Format", "X"), OA("arrayOut"), ON("Array Length Out", 0.0)], false, |c, ev| {
        if !matches!(ev, Ev::Change(0 | 1)) {
            return;
        }
        let Some(a) = c.arr(0) else {
            c.setv(2, Value::None);
            c.set(3, 0.0);
            return;
        };
        let stride = match c.s(1).as_str() {
            "XY" => 2,
            "XYZ" => 3,
            _ => 1,
        };
        let mut seen = std::collections::HashSet::new();
        let mut out = vec![];
        let n = a.len() / stride;
        for i in 0..n {
            let item = &a[i * stride..i * stride + stride];
            let key = item.iter().map(|v| js_number_to_string(*v)).collect::<Vec<_>>().join(",");
            if seen.insert(key) {
                out.extend_from_slice(item);
            }
        }
        let len = out.len();
        c.setv(2, Value::None);
        c.set_arr(2, out);
        c.set(3, len as f64);
    })
}

/// Ops.Array.SmoothArray: moves towards the input array by diff / factor per 17 ms (CABLES.now())
struct SmoothArray {
    arr: PortId,
    mode: PortId,
    inc: PortId,
    dec: PortId,
    next: PortId,
    out: PortId,
    goal: Vec<f64>,
    cur: Vec<f64>,
    last: f64,
    up: f64,
    down: f64,
}

pub fn smooth_array(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Execute");
    let arr = b.in_array("Array In");
    let mode = b.in_bool("Separate inc/dec", false);
    let inc = b.in_float("Inc factor", 4.0);
    let dec = b.in_float("Dec factor", 4.0);
    let next = b.out_trigger("Next");
    let out = b.out_array("Array Out");
    b.e.set(out, Value::Arr(Rc::new(vec![])));
    let mut op = SmoothArray { arr, mode, inc, dec, next, out, goal: vec![], cur: vec![], last: 0.0, up: 4.0, down: 4.0 };
    op.divisors(b.e);
    Box::new(op)
}

impl SmoothArray {
    fn divisors(&mut self, e: &Engine) {
        let fix = |d: f64| {
            let d = if d <= 0.0 || d.is_nan() { 0.0001 } else { d };
            if d <= 1.0 { 1.0 } else { d }
        };
        self.up = fix(e.num(self.inc));
        self.down = fix(if e.bool(self.mode) { e.num(self.dec) } else { e.num(self.inc) });
    }
    fn update(&mut self, e: &mut Engine) {
        let Value::Arr(arr) = e.get(self.arr).clone() else { return };
        let mut reset = false;
        if self.cur.len() != arr.len() {
            self.cur.resize(arr.len(), f64::NAN);
            reset = true;
        }
        let now = e.now * 1000.0;
        let mut tm = 1.0;
        if now - self.last > 500.0 || self.last == 0.0 {
            reset = true;
        } else {
            tm = (now - self.last) / 17.0;
        }
        self.last = now;
        if reset {
            self.cur.copy_from_slice(&arr);
        }
        for i in 0..arr.len() {
            let mut val = self.cur[i];
            let goal = self.goal.get(i).copied().unwrap_or(f64::NAN);
            let diff = goal - val;
            if diff >= 0.0 {
                val += diff / (self.down * tm);
            } else {
                val += diff / (self.up * tm);
            }
            if val > 0.0 && val < 0.000000001 {
                val = 0.0;
            }
            if val == 0.0 || val.is_nan() {
                val = 0.0;
            }
            self.cur[i] = val;
        }
        e.set(self.out, Value::Arr(Rc::new(self.cur.clone())));
        e.trigger(self.next);
    }
}

impl Op for SmoothArray {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.arr {
            if let Value::Arr(a) = e.get(self.arr) {
                if self.goal.len() < a.len() {
                    self.goal.resize(a.len(), 0.0);
                }
                for (i, v) in a.iter().enumerate() {
                    self.goal[i] = if *v == 0.0 || v.is_nan() { 0.0 } else { *v };
                }
            }
        } else if p == self.inc || p == self.dec {
            self.divisors(e);
        } else if p == self.mode {
            self.divisors(e);
            self.update(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        self.update(e);
    }
}

/// Ops.Array.InterpolateArrays
pub fn interpolate_arrays(b: &mut Builder) -> Box<dyn Op> {
    let mut needs = true;
    func(b, &[T("Exe"), A("Array 1"), A("Array 2"), F("perc", 0.0), OT("Next"), OA("Result")], false, move |c, ev| match ev {
        Ev::Change(1..=3) => needs = true,
        Ev::Link(1 | 2) => {
            if c.arr(1).is_none() || c.arr(2).is_none() {
                c.setv(5, Value::None);
            }
        }
        Ev::Trigger(0) => {
            let (Some(a1), Some(a2)) = (c.arr(1), c.arr(2)) else {
                c.setv(5, Value::None);
                return;
            };
            if a1.len() < a2.len() {
                c.setv(5, Value::None);
                return;
            }
            if needs {
                let p = c.n(3);
                let result: Vec<f64> = a1.iter().enumerate().map(|(i, v1)| (a2.get(i).copied().unwrap_or(f64::NAN) - v1) * p + v1).collect();
                needs = false;
                c.set_arr(5, result);
            }
            c.trig(4);
        }
        _ => {}
    })
}

// Ops.Array.ArrayChunk -------------------------------------------------------------------------

struct ArrayChunk {
    arr: PortId,
    begin: PortId,
    size: PortId,
    circular: PortId,
    out: PortId,
    out_length: PortId,
}

pub fn array_chunk(b: &mut Builder) -> Box<dyn Op> {
    Box::new(ArrayChunk {
        arr: b.in_array("Input Array"),
        begin: b.in_float("Begin Index", 0.0),
        size: b.in_float("Chunk Size", 1.0),
        circular: b.in_bool("Circular", false),
        out: b.out_array("Output Array"),
        out_length: b.out_number("Array length"),
    })
}

impl Op for ArrayChunk {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        // JS reuses one output array (setRef); downstream aliasing is not modelled.
        let arr = e.get(self.arr).clone();
        let mut begin = e.num(self.begin).floor();
        let size = e.num(self.size).floor();
        let circular = e.bool(self.circular);
        let len = match &arr {
            Value::Arr(a) => a.len(),
            Value::Obj(o) => match o.downcast_ref::<StrArray>() {
                Some(s) => s.0.len(),
                None => return,
            },
            _ => {
                e.set(self.out, Value::None);
                return;
            }
        } as f64;
        if begin < 0.0 {
            begin = 0.0;
        }
        if circular && begin >= len {
            begin %= len;
        }
        if !(size >= 1.0) {
            e.set(self.out, Value::None);
            return;
        }
        let end = size + begin;
        // Math.min(inArr.length, begin + end) - begin  (sic: begin + end)
        let mut new_len = js_min_signed_zero(len, begin + end) - begin;
        if new_len < 0.0 {
            new_len = 0.0;
        }
        new_len = js_min_signed_zero(new_len, size);
        if new_len.is_nan() {
            new_len = 0.0;
        }
        let (b0, n) = (begin as usize, new_len as usize);
        let out = match &arr {
            Value::Arr(a) => Value::Arr(Rc::new((b0..b0 + n).map(|i| a.get(i).copied().unwrap_or(f64::NAN)).collect())),
            Value::Obj(o) => {
                let s = o.downcast_ref::<StrArray>().unwrap();
                Value::Obj(Rc::new(StrArray((b0..b0 + n).map(|i| s.0.get(i).cloned().unwrap_or_default()).collect())))
            }
            _ => return,
        };
        e.set_num(self.out_length, new_len);
        e.set(self.out, out);
    }
}

/// Ops.Array.SwitchArrayMultiPort_v2
pub fn switch_array_multi_port_v2(b: &mut Builder) -> Box<dyn Op> {
    let (m, index, result, num) = switch_op(b, "Arrays", Kind::Array, "Number");
    multi_op(m, vec![index], vec![result, num], switch_update)
}

/// Ops.Array.ArrayMergeMultiPort
pub fn array_merge_multi_port(b: &mut Builder) -> Box<dyn Op> {
    let m = Multi::new(b, "Arrays", Dir::In, Kind::Array, 2);
    let out = b.out_array("Result");
    let groups = b.out_array("Groups");
    let len = b.out_number("Array length");
    multi_op(m, vec![], vec![out, groups, len], |o, e| {
        let (mut arr, mut g) = (vec![], vec![]);
        for (i, p) in o.multi.ports().iter().enumerate() {
            if let Value::Arr(a) = e.get(*p) {
                arr.extend_from_slice(a);
                g.extend(std::iter::repeat(i as f64).take(a.len()));
            }
        }
        let n = arr.len();
        e.set(o.outs[0], Value::Arr(Rc::new(arr)));
        e.set(o.outs[1], Value::Arr(Rc::new(g)));
        e.set_num(o.outs[2], n as f64);
    })
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Array.ArrayChunk", array_chunk);
    r.insert("Ops.Array.ArrayMerge_v3", array_merge_v3);
    r.insert("Ops.Array.ArrayMergeMultiPort", array_merge_multi_port);
    r.insert("Ops.Array.ArrayRemoveFalsy", array_remove_falsy);
    r.insert("Ops.Array.ArrayReverse", array_reverse);
    r.insert("Ops.Array.ArrayUnique", array_unique);
    r.insert("Ops.Array.CopyArray", copy_array);
    r.insert("Ops.Array.CopyArraySimple", copy_array_simple);
    r.insert("Ops.Array.CropArray", crop_array);
    r.insert("Ops.Array.CutArray", cut_array);
    r.insert("Ops.Array.FilterValidArray", filter_valid_array);
    r.insert("Ops.Array.FlattenArray", flatten_array);
    r.insert("Ops.Array.GateArray_v2", gate_array_v2);
    r.insert("Ops.Array.InterpolateArrays", interpolate_arrays);
    r.insert("Ops.Array.InterpolateNumbersArray", interpolate_numbers_array);
    r.insert("Ops.Array.RotateArray", rotate_array);
    r.insert("Ops.Array.SmoothArray", smooth_array);
    r.insert("Ops.Array.SwitchArrayMultiPort_v2", switch_array_multi_port_v2);
}
