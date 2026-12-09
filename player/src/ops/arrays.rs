//! Array ops (number arrays carried as `Value::Arr`).

use crate::engine::{Builder, Engine, Op, PortId, Value};
use std::rc::Rc;

// Ops.Array.Array_v3 -----------------------------------------------------------------------------

struct ArrayV3 {
    length: PortId,
    mode: PortId,
    default_value: PortId,
    reverse: PortId,
    out: PortId,
    out_length: PortId,
    /// selectIndex: only replaced when the switch holds a known value
    select: u8,
}

const MODE_NUMBER: u8 = 0;
const MODE_1_TO_4: u8 = 1;
const MODE_0_TO_1: u8 = 2;

pub fn array_v3(b: &mut Builder) -> Box<dyn Op> {
    let mut op = ArrayV3 {
        length: b.in_float("Array length", 10.0),
        mode: b.in_string("Mode select", "Number"),
        default_value: b.in_float("Default Value", 0.0),
        reverse: b.in_bool("Reverse", false),
        out: b.out_array("Array"),
        out_length: b.out_number("Array length out"),
        select: MODE_NUMBER,
    };
    op.on_filter_change(b.e);
    Box::new(op)
}

impl ArrayV3 {
    fn on_filter_change(&mut self, e: &mut Engine) {
        match e.get(self.mode).as_str().as_str() {
            "Number" => self.select = MODE_NUMBER,
            "1,2,3,4" => self.select = MODE_1_TO_4,
            "0-1" => self.select = MODE_0_TO_1,
            _ => {}
        }
        self.reset(e);
    }

    fn reset(&mut self, e: &mut Engine) {
        let len = e.num(self.length);
        let value = e.num(self.default_value);
        let mut arr = Vec::new();
        // `for (i = 0; i < arrLength; i++)` with a possibly fractional / NaN length
        let count = || (0..).map(|i| i as f64).take_while(|&i| i < len);
        match self.select {
            MODE_NUMBER => arr.extend(count().map(|_| value)),
            MODE_1_TO_4 => arr.extend(count()),
            _ => {
                if len > 1.0 {
                    arr.extend(count().map(|i| i / (len - 1.0)));
                } else {
                    arr.push(0.0);
                }
            }
        }
        if e.bool(self.reverse) {
            arr.reverse();
        }
        let n = arr.len() as f64;
        e.set(self.out, Value::Arr(Rc::new(arr)));
        e.set_num(self.out_length, n);
    }
}

impl Op for ArrayV3 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.mode {
            self.on_filter_change(e);
        } else if p == self.reverse || p == self.default_value || p == self.length {
            self.reset(e);
        }
    }
}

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
        let n = e.num(self.num_values).abs().floor();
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
