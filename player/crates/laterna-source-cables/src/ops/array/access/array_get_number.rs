use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::js::js_trim;
use super::arr3_index::arr3_index;

/// JS parseFloat: the longest numeric prefix after leading whitespace.
fn arr3_parse_float(s: &str) -> f64 {
    let t = js_trim(s);
    let body = t.strip_prefix(['+', '-']).unwrap_or(t);
    let neg = t.starts_with('-');
    if body.starts_with("Infinity") {
        return if neg { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    for end in (1..=t.len()).rev() {
        if !t.is_char_boundary(end) {
            continue;
        }
        let p = &t[..end];
        if !p.ends_with(|c: char| c.is_ascii_digit() || c == '.') {
            continue;
        }
        if let Ok(x) = p.parse::<f64>() {
            return x;
        }
    }
    f64::NAN
}

// Ops.Array.ArrayGetNumber
struct ArrayGetNumber {
    array: PortId,
    index: PortId,
    invalid: PortId,
    value: PortId,
    valid: PortId,
}

pub fn array_get_number(b: &mut Builder) -> Box<dyn Op> {
    let op = ArrayGetNumber {
        array: b.in_array("array"),
        index: b.in_float("index", 0.0),
        invalid: b.in_float("Value Invalid Index", 0.0),
        value: b.out_number("value"),
        valid: b.out_number("Valid Index"),
    };
    // outBoolNum("Valid Index", true): booleans as 0/1
    b.e.set_num(op.valid, 1.0);
    Box::new(op)
}

impl Op for ArrayGetNumber {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p != self.array && p != self.index {
            return;
        }
        let arr = e.get(self.array).clone();
        if matches!(arr, Value::None) {
            return;
        }
        // isNaN(input) ? invalid : parseFloat(input)
        let num = match arr3_index(&arr, e.num(self.index)) {
            None => f64::NAN,
            Some(Value::Num(x)) => x,
            Some(v) => {
                if v.num().is_nan() { f64::NAN } else { arr3_parse_float(&v.as_str()) }
            }
        };
        if num.is_nan() {
            let inv = e.num(self.invalid);
            e.set_num(self.value, inv);
            e.set_num(self.valid, 0.0);
        } else {
            e.set_num(self.valid, 1.0);
            e.set_num(self.value, num);
        }
    }
}
