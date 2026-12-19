//! Ops.Array.Array_v3

use std::rc::Rc;
use crate::engine::{Builder, Engine, MAX_ELEMENTS, Op, PortId, Value};
use crate::ops::array::util::js_loop_count;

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
        let len = e.limit("Array", e.num(self.length), MAX_ELEMENTS);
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

// Ops.Array.Array_v2
struct ArrayV2 {
    length: PortId,
    mode: PortId,
    default_value: PortId,
    out: PortId,
    out_length: PortId,
    /// selectIndex: 0 Number, 1 "1,2,3,4", 2 "0-1", 3 "1-0"; kept for unknown values
    select: u8,
}

pub fn array_v2(b: &mut Builder) -> Box<dyn Op> {
    let mut op = ArrayV2 {
        length: b.in_float("Array length", 10.0),
        mode: b.in_string("Mode select", "Number"),
        default_value: b.in_float("Default Value", 0.0),
        out: b.out_array("Array"),
        out_length: b.out_number("Array length out"),
        select: 0,
    };
    op.on_filter_change(b.e);
    op.reset(b.e);
    Box::new(op)
}

impl ArrayV2 {
    fn on_filter_change(&mut self, e: &mut Engine) {
        let mode = e.get(self.mode).as_str();
        if let Some(i) = ["Number", "1,2,3,4", "0-1", "1-0"].iter().position(|m| *m == mode) {
            self.select = i as u8;
        }
        self.reset(e);
    }

    fn reset(&mut self, e: &mut Engine) {
        let len = e.limit("Array", e.num(self.length), MAX_ELEMENTS);
        let value = e.num(self.default_value);
        let idx = (0..js_loop_count(len)).map(|i| i as f64);
        let arr: Vec<f64> = match self.select {
            0 => idx.map(|_| value).collect(),
            1 => idx.collect(),
            2 => idx.map(|i| i / len).collect(),
            _ => idx.map(|i| 1.0 - i / len).collect(),
        };
        let n = arr.len() as f64;
        e.set(self.out, Value::Arr(Rc::new(arr))); // setRef
        e.set_num(self.out_length, n);
    }
}

impl Op for ArrayV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.mode {
            self.on_filter_change(e);
        } else if p == self.default_value || p == self.length {
            self.reset(e);
        }
    }
}
