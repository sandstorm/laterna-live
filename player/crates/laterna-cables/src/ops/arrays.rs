//! Array ops (number arrays carried as `Value::Arr`).

use crate::engine::{Builder, Engine, Op, PortId, Value, MAX_ELEMENTS};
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

// --- arrays2 -------------------------------------------------------------------------------------
//
// Ops.Array.ArrayMathArray, ArrayMultiply, ParseArray_v2, RandomNumbersArray3(_v2) and
// TransformArray3 were renamed or removed in cables after the public exports that use them were
// made; they are ported from the code bundled in those exports (conformance/legacy-ops holds the
// same code for the reference runtime).

/// A JavaScript array of strings (StringToArray / ParseArray with "Numbers" off). Array ports
/// carry it as `Value::Obj`; `Value::Arr` only holds numbers.
pub struct StrArray(pub Vec<String>);

/// JavaScript WhiteSpace + LineTerminator (what `\s` and String.prototype.trim strip).
fn js_space(c: char) -> bool {
    matches!(c, '\u{9}'..='\u{d}' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}

fn js_trim(s: &str) -> &str {
    s.trim_matches(js_space)
}

/// Number(string) (StringToNumber): trimmed, "" -> 0, 0x/0o/0b integers, [+-]Infinity, decimal
/// literals; anything else is NaN.
pub fn js_number(s: &str) -> f64 {
    let s = js_trim(s);
    if s.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [("0x", 16), ("0X", 16), ("0o", 8), ("0O", 8), ("0b", 2), ("0B", 2)] {
        if let Some(digits) = s.strip_prefix(prefix) {
            if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
                return f64::NAN;
            }
            return digits.chars().fold(0.0, |acc, c| acc * radix as f64 + c.to_digit(radix).unwrap() as f64);
        }
    }
    let unsigned = s.strip_prefix(['+', '-']).unwrap_or(s);
    if unsigned == "Infinity" {
        return if s.starts_with('-') { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    // StrUnsignedDecimalLiteral: digits [. digits] | . digits, optional exponent
    let b = unsigned.as_bytes();
    let int_digits = b.iter().take_while(|c| c.is_ascii_digit()).count();
    let mut i = int_digits;
    let mut frac_digits = 0;
    if b.get(i) == Some(&b'.') {
        i += 1;
        frac_digits = b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
        i += frac_digits;
    }
    if int_digits + frac_digits == 0 {
        return f64::NAN;
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(b.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        let exp_digits = b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
        if exp_digits == 0 {
            return f64::NAN;
        }
        i += exp_digits;
    }
    if i != b.len() {
        return f64::NAN;
    }
    s.parse().unwrap_or(f64::NAN)
}

/// Number.prototype.toString() (radix 10): shortest round-trip digits, plain notation for
/// decimal exponents in [-7, 21), exponential otherwise.
pub fn js_number_to_string(x: f64) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x == 0.0 {
        return "0".into(); // -0 too
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    let sign = if x < 0.0 { "-" } else { "" };
    // Rust's {:e} prints the shortest round-trip digits: "d.ddde-7"
    let sci = format!("{:e}", x.abs());
    let (mantissa, exp) = sci.split_once('e').unwrap();
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let k = digits.len() as i32;
    let n = exp.parse::<i32>().unwrap() + 1; // position of the decimal point
    let body = if k <= n && n <= 21 {
        digits.clone() + &"0".repeat((n - k) as usize)
    } else if 0 < n && n <= 21 {
        format!("{}.{}", &digits[..n as usize], &digits[n as usize..])
    } else if -6 < n && n <= 0 {
        format!("0.{}{}", "0".repeat((-n) as usize), digits)
    } else {
        let e = n - 1;
        let es = if e >= 0 { format!("+{e}") } else { e.to_string() };
        if k == 1 { format!("{digits}e{es}") } else { format!("{}.{}e{es}", &digits[..1], &digits[1..]) }
    };
    format!("{sign}{body}")
}

/// String.prototype.split(sep) with a string separator; an empty one splits into characters
/// (UTF-16 code units in JavaScript: differs only for characters outside the BMP).
fn js_split(s: &str, sep: &str) -> Vec<String> {
    if sep.is_empty() {
        return s.chars().map(String::from).collect();
    }
    s.split(sep).map(String::from).collect()
}

/// Math.min / Math.max: NaN wins; -0 is smaller than +0.
fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else {
        a.min(b)
    }
}
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_positive() { a } else { b }
    } else {
        a.max(b)
    }
}

/// Math.round: halves round towards +Infinity.
fn js_round(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

/// Iterations of `for (i = 0; i < n; i++)` with a possibly fractional / NaN bound.
fn js_loop_count(n: f64) -> usize {
    if n > 0.0 { n.ceil().min(u32::MAX as f64) as usize } else { 0 }
}

/// `out.set(null); out.set(arr);`
fn set_array_twice(e: &mut Engine, out: PortId, v: Value) {
    e.set(out, Value::None);
    e.set(out, v);
}

// Ops.Array.ArrayMathArray (legacy) -------------------------------------------------------------

struct ArrayMathArray {
    a: PortId,
    b: PortId,
    func: PortId,
    out: PortId,
    out_length: PortId,
    /// index into ["+", "-", "*", "/", "%", "min", "max"]; kept when the switch holds an unknown value
    mode: u8,
}

pub fn array_math_array(b: &mut Builder) -> Box<dyn Op> {
    let mut op = ArrayMathArray {
        a: b.in_array("array 0"),
        b: b.in_array("array 1"),
        func: b.in_string("Math function", "+"),
        out: b.out_array("Array result"),
        out_length: b.out_number("Array length"),
        mode: 0,
    };
    op.update(b.e);
    Box::new(op)
}

impl ArrayMathArray {
    fn update(&mut self, e: &mut Engine) {
        // JS empties its result array in place first (l.length = 0), also when nothing is set
        // below; that aliasing is not modelled (downstream ops keep the last array they got).
        let (a, b) = match (e.get(self.a), e.get(self.b)) {
            (Value::Arr(a), Value::Arr(b)) => (a.clone(), b.clone()),
            (Value::None, _) | (_, Value::None) => {
                e.set_num(self.out_length, 0.0);
                return;
            }
            _ => return, // string arrays (StrArray): not supported
        };
        if a.len() != b.len() {
            return; // ui error "Arrays do not have the same length !"
        }
        let f: fn(f64, f64) -> f64 = match self.mode {
            0 => |x, y| x + y,
            1 => |x, y| x - y,
            2 => |x, y| x * y,
            3 => |x, y| x / y,
            4 => |x, y| x % y,
            5 => js_min,
            _ => js_max,
        };
        let r: Vec<f64> = a.iter().zip(b.iter()).map(|(&x, &y)| f(x, y)).collect();
        let n = r.len() as f64;
        e.set(self.out, Value::None);
        e.set_num(self.out_length, n);
        e.set(self.out, Value::Arr(Rc::new(r)));
    }
}

impl Op for ArrayMathArray {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.func {
            let f = e.get(self.func).as_str();
            if let Some(i) = ["+", "-", "*", "/", "%", "min", "max"].iter().position(|m| *m == f) {
                self.mode = i as u8;
            }
        }
        self.update(e);
    }
}

// Ops.Array.ArrayMultiply (legacy) --------------------------------------------------------------

struct ArrayMultiply {
    arr: PortId,
    value: PortId,
    out: PortId,
}

pub fn array_multiply(b: &mut Builder) -> Box<dyn Op> {
    let op = ArrayMultiply { arr: b.in_array("In"), value: b.in_float("Value", 1.0), out: b.out_array("Result") };
    b.e.set(op.out, Value::Arr(Rc::new(vec![])));
    Box::new(op)
}

impl Op for ArrayMultiply {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let Value::Arr(arr) = e.get(self.arr).clone() else { return };
        let mul = e.num(self.value);
        set_array_twice(e, self.out, Value::Arr(Rc::new(arr.iter().map(|x| x * mul).collect())));
    }
}

// Ops.Array.ParseArray_v2 (legacy) and Ops.Array.StringToArray_v2 ----------------------------------

struct StringToArray {
    text: PortId,
    separator: PortId,
    numbers: PortId,
    /// StringToArray_v2 only
    trim: Option<PortId>,
    split_lines: Option<PortId>,
    arr: PortId,
    parsed: PortId,
    len: PortId,
}

pub fn parse_array_v2(b: &mut Builder) -> Box<dyn Op> {
    let text = b.in_string("text", "1,2,3");
    let separator = b.in_string("separator", ",");
    let numbers = b.in_bool("Numbers", true);
    let parsed = b.out_trigger("Parsed");
    let arr = b.out_array("array");
    let len = b.out_number("length");
    let mut op = StringToArray { text, separator, numbers, trim: None, split_lines: None, arr, parsed, len };
    op.parse(b.e);
    Box::new(op)
}

pub fn string_to_array_v2(b: &mut Builder) -> Box<dyn Op> {
    let mut op = StringToArray {
        text: b.in_string("text", "1,2,3"),
        separator: b.in_string("separator", ","),
        numbers: b.in_bool("Numbers", true),
        trim: Some(b.in_bool("Trim", true)),
        split_lines: Some(b.in_bool("Split Lines", false)),
        arr: b.out_array("array"),
        parsed: b.out_trigger("Parsed"),
        len: b.out_number("length"),
    };
    op.parse(b.e);
    Box::new(op)
}

impl StringToArray {
    fn parse(&mut self, e: &mut Engine) {
        if !e.bool(self.text) {
            set_array_twice(e, self.arr, Value::Arr(Rc::new(vec![])));
            e.set_num(self.len, 0.0);
            return;
        }
        let v2 = self.trim.is_some();
        let trim = self.trim.is_some_and(|p| e.bool(p));
        let mut text = e.get(self.text).as_str();
        if trim {
            text = js_trim(&text).to_string();
        }
        let mut sep = e.get(self.separator).as_str();
        if v2 && sep == "\\n" {
            sep = "\n".into();
        }
        if self.split_lines.is_some_and(|p| e.bool(p)) {
            sep = "\n".into();
        }
        let mut r = js_split(&text, &sep);
        if r.last().is_some_and(|s| s.is_empty()) {
            r.pop();
        }
        e.set_num(self.len, r.len() as f64);
        if trim {
            for s in &mut r {
                *s = js_trim(s).to_string();
            }
        }
        let v = if e.bool(self.numbers) {
            Value::Arr(Rc::new(r.iter().map(|s| js_number(s)).collect()))
        } else {
            Value::Obj(Rc::new(StrArray(r)))
        };
        if v2 {
            e.set(self.arr, v); // setRef
        } else {
            set_array_twice(e, self.arr, v);
        }
        e.trigger(self.parsed);
    }
}

impl Op for StringToArray {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        self.parse(e); // every in port parses
    }
}

// Ops.Array.ArrayToString_v3 ------------------------------------------------------------------------

struct ArrayToStringV3 {
    arr: PortId,
    separator: PortId,
    prefix: PortId,
    new_line: PortId,
    out: PortId,
}

pub fn array_to_string_v3(b: &mut Builder) -> Box<dyn Op> {
    Box::new(ArrayToStringV3 {
        arr: b.in_array("Array"),
        separator: b.in_string("Seperator", ","),
        prefix: b.in_string("Prefix", ""),
        new_line: b.in_bool("New Line", false),
        out: b.out_string("Result"),
    })
}

impl Op for ArrayToStringV3 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let prefix = e.get(self.prefix).as_str();
        let mut sep = e.get(self.separator).as_str();
        if e.bool(self.new_line) {
            sep.push('\n');
        }
        sep += &prefix;
        // Array.prototype.join; undefined/null elements (NaN here) would print "" in JavaScript
        let items: Option<Vec<String>> = match e.get(self.arr) {
            Value::Arr(a) => Some(a.iter().map(|&x| js_number_to_string(x)).collect()),
            Value::Obj(o) => o.downcast_ref::<StrArray>().map(|s| s.0.clone()),
            _ => None,
        };
        let result = items.map_or(String::new(), |items| prefix + &items.join(&sep));
        e.set(self.out, Value::Str(result.into()));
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

// Ops.Array.PointArray.PointsSphereRandom ------------------------------------------------------------

struct PointsSphereRandom {
    num: PortId,
    size: PortId,
    seed: PortId,
    dist_rand: PortId,
    distrib: PortId,
    out: PortId,
    out_total: PortId,
    out_length: PortId,
}

pub fn points_sphere_random(b: &mut Builder) -> Box<dyn Op> {
    let mut op = PointsSphereRandom {
        num: b.in_float("Amount of points", 100.0),
        size: b.in_float("Sphere size", 1.0),
        seed: b.in_float("Random seed", 0.0),
        dist_rand: b.in_float("Random distance from sphere", 0.0),
        distrib: b.in_string("Distribution", "Uniform"),
        out: b.out_array("Array out"),
        out_total: b.out_number("Total points"),
        out_length: b.out_number("Array length"),
    };
    b.e.set(op.out, Value::Arr(Rc::new(vec![])));
    op.generate(b.e);
    Box::new(op)
}

impl PointsSphereRandom {
    fn generate(&mut self, e: &mut Engine) {
        let num = e.limit("PointsSphereRandom", e.num(self.num), MAX_ELEMENTS / 3.0);
        let len = js_round(num) * 3.0;
        if len.is_nan() {
            return; // verts.length = NaN throws in JavaScript
        }
        let mut verts = vec![f64::NAN; len.max(0.0) as usize];
        e.random_seed = e.num(self.seed);
        // quat.create / vec3.create are Float32Arrays: every store rounds to f32
        let mut q = [0f32; 4];
        let mut v = [0f32; 3];
        let dist = match e.get(self.distrib).as_str().as_str() {
            "Poles" => 1,
            "Half" => 2,
            _ => 0,
        };
        let d_rand = e.num(self.dist_rand);
        let size = e.num(self.size);
        for i in 0..js_loop_count(num) {
            for c in q.iter_mut() {
                let r = e.seeded_random();
                *c = if dist == 0 { r * 2.0 - 1.0 } else { r } as f32;
            }
            // quat.normalize (vec4.normalize)
            let [x, y, z, w] = q.map(|c| c as f64);
            let mut l = x * x + y * y + z * z + w * w;
            if l > 0.0 {
                l = 1.0 / l.sqrt();
            }
            q = [(x * l) as f32, (y * l) as f32, (z * l) as f32, (w * l) as f32];

            v[0] = if dist != 2 && i % 2 == 0 { -size } else { size } as f32;
            v[1] = 0.0;
            v[2] = 0.0;
            if d_rand != 0.0 {
                v[0] = (v[0] as f64 - e.random.next() * d_rand) as f32; // Math.random()
            }
            v = transform_quat(v, q);
            if verts.len() < i * 3 + 3 {
                verts.resize(i * 3 + 3, f64::NAN);
            }
            for k in 0..3 {
                verts[i * 3 + k] = v[k] as f64;
            }
        }
        let n = verts.len() as f64;
        set_array_twice(e, self.out, Value::Arr(Rc::new(verts)));
        e.set_num(self.out_total, n / 3.0);
        e.set_num(self.out_length, n);
    }
}

/// gl-matrix vec3.transformQuat (Float32Array in and out, f64 arithmetic)
fn transform_quat(a: [f32; 3], q: [f32; 4]) -> [f32; 3] {
    let [qx, qy, qz, qw] = q.map(|c| c as f64);
    let [vx, vy, vz] = a.map(|c| c as f64);
    let mut tx = qy * vz - qz * vy;
    let mut ty = qz * vx - qx * vz;
    let mut tz = qx * vy - qy * vx;
    tx += tx;
    ty += ty;
    tz += tz;
    [
        (vx + qw * tx + qy * tz - qz * ty) as f32,
        (vy + qw * ty + qz * tx - qx * tz) as f32,
        (vz + qw * tz + qx * ty - qy * tx) as f32,
    ]
}

impl Op for PointsSphereRandom {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        self.generate(e);
    }
    fn link_changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.out {
            self.generate(e); // outArray.onLinkChanged = generate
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

// Ops.Array.Array_v2 ----------------------------------------------------------------------------------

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

#[cfg(test)]
mod arrays2_tests {
    use super::*;

    #[test]
    fn number_to_string_matches_javascript() {
        for (x, s) in [
            (0.0, "0"), (-0.0, "0"), (1.0, "1"), (-1.5, "-1.5"), (0.1 + 0.2, "0.30000000000000004"), (100.0, "100"),
            (1e21, "1e+21"), (1e20, "100000000000000000000"), (123456789012345680000.0, "123456789012345680000"),
            (0.000001, "0.000001"), (0.0000001, "1e-7"), (1.5e-7, "1.5e-7"), (2.5e25, "2.5e+25"), (f64::NAN, "NaN"),
            (f64::INFINITY, "Infinity"), (f64::NEG_INFINITY, "-Infinity"), (0.123, "0.123"), (12.5, "12.5"),
        ] {
            assert_eq!(js_number_to_string(x), s, "{x}");
        }
    }

    #[test]
    fn number_from_string_matches_javascript() {
        let nan = |s: &str| js_number(s).is_nan();
        assert_eq!(js_number(" 12 "), 12.0);
        assert_eq!(js_number(""), 0.0);
        assert_eq!(js_number("\n"), 0.0);
        assert_eq!(js_number(".5"), 0.5);
        assert_eq!(js_number("5."), 5.0);
        assert_eq!(js_number("-1e3"), -1000.0);
        assert_eq!(js_number("0x1F"), 31.0);
        assert_eq!(js_number("-Infinity"), f64::NEG_INFINITY);
        assert!(nan("inf") && nan("NaN") && nan("1,5") && nan("-0x1") && nan("e5") && nan("1e") && nan("hund") && nan("."));
    }

    #[test]
    fn split_and_trim_match_javascript() {
        assert_eq!(js_split("a,b,", ","), ["a", "b", ""]);
        assert_eq!(js_split("abc", ""), ["a", "b", "c"]);
        assert_eq!(js_trim("\u{feff} x\u{a0}\n"), "x");
        assert_eq!(js_trim("\u{85}x"), "\u{85}x"); // NEL is not JavaScript whitespace
        assert_eq!(js_min(0.0, -0.0).to_bits(), (-0.0f64).to_bits());
        assert!(js_max(1.0, f64::NAN).is_nan());
    }
}

// --- arr3 ---

/// `arr[i]` of a JS array port value (numbers or strings); None = undefined.
fn arr3_index(v: &Value, i: f64) -> Option<Value> {
    if !(i >= 0.0) || i.fract() != 0.0 {
        return None;
    }
    let i = i as usize;
    match v {
        Value::Arr(a) => a.get(i).map(|x| Value::Num(*x)),
        Value::Obj(o) => o.downcast_ref::<StrArray>().and_then(|s| s.0.get(i)).map(|s| Value::Str(s.as_str().into())),
        _ => None,
    }
}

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

// Ops.Array.ArrayGetNumber ---------------------------------------------------------------------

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

// Ops.Array.ArrayGetString ---------------------------------------------------------------------

struct ArrayGetString {
    array: PortId,
    index: PortId,
    result: PortId,
}

pub fn array_get_string(b: &mut Builder) -> Box<dyn Op> {
    Box::new(ArrayGetString { array: b.in_array("array"), index: b.in_float("index", 0.0), result: b.out_string("result") })
}

impl Op for ArrayGetString {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let arr = e.get(self.array).clone();
        if matches!(arr, Value::None) {
            return;
        }
        // result.set(arr[index]): the raw element (a number stays a number), undefined -> None
        let v = arr3_index(&arr, e.num(self.index)).unwrap_or(Value::None);
        e.set(self.result, v);
    }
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
        let mut new_len = js_min(len, begin + end) - begin;
        if new_len < 0.0 {
            new_len = 0.0;
        }
        new_len = js_min(new_len, size);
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

// Ops.Array.ArrayBuffer ------------------------------------------------------------------------

struct ArrayBuffer {
    exec: PortId,
    val: PortId,
    next: PortId,
    out: PortId,
    out_length: PortId,
    max_length: PortId,
    reset: PortId,
    arr: Vec<f64>,
}

pub fn array_buffer(b: &mut Builder) -> Box<dyn Op> {
    let mut op = ArrayBuffer {
        exec: b.in_trigger("exec"),
        val: b.in_float("Value", 0.0),
        next: b.out_trigger("Trigger out"),
        out: b.out_array("Result"),
        out_length: b.out_number("Array length"),
        max_length: b.in_float("Max Length", 100.0),
        reset: b.in_trigger("Reset"),
        arr: Vec::new(),
    };
    op.do_reset(b.e);
    Box::new(op)
}

impl ArrayBuffer {
    fn do_reset(&mut self, e: &mut Engine) {
        let n = e.num(self.max_length).floor().abs();
        let n = if n.is_finite() { e.limit("ArrayBuffer", n, MAX_ELEMENTS) as usize } else { 0 };
        self.arr = vec![0.0; n];
        set_array_twice(e, self.out, Value::Arr(Rc::new(self.arr.clone())));
        e.set_num(self.out_length, 0.0);
    }
}

impl Op for ArrayBuffer {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.max_length {
            self.do_reset(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.reset {
            self.do_reset(e);
        } else if p == self.exec {
            let v = e.num(self.val);
            // with length 0, arr[-1] = v adds no element
            if let Some(last) = self.arr.len().checked_sub(1) {
                self.arr.rotate_left(1);
                self.arr[last] = v;
            }
            e.set(self.out, Value::Arr(Rc::new(self.arr.clone())));
            e.set_num(self.out_length, self.arr.len() as f64);
            e.trigger(self.next);
        }
    }
}

// Ops.Array.PointArray.CircularPoints_v2 -------------------------------------------------------

struct CircularPointsV2 {
    radius: PortId,
    segments: PortId,
    percent: PortId,
    round_offset: PortId,
    point_rad_offset: PortId,
    offset: PortId,
    point_offset: PortId,
    point_offset_z: PortId,
    offset_rot: PortId,
    rotation: PortId,
    plane: PortId,
    close: PortId,
    direction: PortId,
    out: PortId,
    out_rot: PortId,
    out_total: PortId,
    out_length: PortId,
}

pub fn circular_points_v2(b: &mut Builder) -> Box<dyn Op> {
    let mut op = CircularPointsV2 {
        radius: b.in_float("Radius", 1.0),
        segments: b.in_float("Round Segments", 40.0),
        percent: b.in_float("Rounds", 1.0),
        round_offset: b.in_float("Radius Add Round", 0.0),
        point_rad_offset: b.in_float("Radius Add Point", 0.0),
        offset: b.in_float("Offset", 0.0),
        point_offset: b.in_float("Point Offset XY", 0.0),
        point_offset_z: b.in_float("Point Offset Z", 0.0),
        offset_rot: b.in_float("Offset rotation", 0.0),
        rotation: b.in_float("Rotate", 0.0),
        plane: b.in_string("Plane", "XY"),
        close: b.in_bool("Loop", false),
        direction: b.in_string("Rotation Direction", "Anticlockwise"),
        out: b.out_array("Points"),
        out_rot: b.out_array("Rotation"),
        out_total: b.out_number("Total points"),
        out_length: b.out_number("Array lengths"),
    };
    op.calc(b.e);
    Box::new(op)
}

impl CircularPointsV2 {
    fn calc(&mut self, e: &mut Engine) {
        let segs = js_max(3.0, e.num(self.segments).floor());
        let deg = std::f64::consts::PI / 180.0;
        let offset_rot = e.num(self.offset_rot) * deg;
        let r = e.num(self.radius);
        let off_z = e.num(self.point_offset_z);
        let mul = if e.get(self.direction).as_str() == "Clockwise" { -1.0 } else { 1.0 };
        let (percent, point_offset, offset) = (e.num(self.percent), e.num(self.point_offset), e.num(self.offset));
        let (round_off, rot, prad) = (e.num(self.round_offset), e.num(self.rotation), e.num(self.point_rad_offset));
        let plane = e.get(self.plane).as_str();
        let mut points = Vec::new();
        let mut rots = Vec::new();
        let mut i = 0.0;
        let end = e.limit("CircularPoints", segs * percent, MAX_ELEMENTS / 3.0);
        while i < end {
            let progress = i * point_offset + offset;
            let radius_off = (i / segs).floor() * round_off;
            let mut a = (360.0 / segs) * (i + progress) * deg;
            a *= mul;
            a += rot * deg;
            let pos_r = r + radius_off + prad * i;
            let (x, y, z) = (a.cos() * pos_r, a.sin() * pos_r, i * off_z);
            let d = (a - offset_rot) * (180.0 / std::f64::consts::PI);
            match plane.as_str() {
                "XY" => {
                    rots.extend([0.0, 0.0, d]);
                    points.extend([x, y, z]);
                }
                "XZ" => {
                    rots.extend([0.0, -d, 0.0]);
                    points.extend([x, z, y]);
                }
                "YZ" => {
                    rots.extend([d, 0.0, 0.0]);
                    points.extend([z, x, y]);
                }
                _ => {}
            }
            i += 1.0;
        }
        if e.bool(self.close) {
            // points[0..3] are undefined on an empty array -> NaN as numbers
            let p0: Vec<f64> = (0..3).map(|k| points.get(k).copied().unwrap_or(f64::NAN)).collect();
            let r0: Vec<f64> = (0..3).map(|k| rots.get(k).copied().unwrap_or(f64::NAN)).collect();
            points.extend(p0);
            rots.extend(r0);
        }
        let n = points.len() as f64;
        e.set(self.out, Value::Arr(Rc::new(points)));
        e.set(self.out_rot, Value::Arr(Rc::new(rots)));
        e.set_num(self.out_total, n / 3.0);
        e.set_num(self.out_length, n);
    }
}

impl Op for CircularPointsV2 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        self.calc(e);
    }
}

// Ops.Array.ArrayMath (legacy) -----------------------------------------------------------------

struct ArrayMath {
    arr: PortId,
    num: PortId,
    func: PortId,
    out: PortId,
    out_length: PortId,
    /// index into ["+", "-", "*", "/", "%", "min", "max"]; kept when the switch holds an unknown value
    mode: u8,
}

pub fn array_math(b: &mut Builder) -> Box<dyn Op> {
    let mut op = ArrayMath {
        arr: b.in_array("array 0"),
        num: b.in_float("Number for math", 0.0),
        func: b.in_string("Math function", "+"),
        out: b.out_array("Array result"),
        out_length: b.out_number("Array length"),
        mode: 0,
    };
    op.update(b.e);
    Box::new(op)
}

impl ArrayMath {
    fn update(&mut self, e: &mut Engine) {
        let a = match e.get(self.arr) {
            Value::Arr(a) => a.clone(),
            Value::None => {
                e.set_num(self.out_length, 0.0);
                e.set(self.out, Value::None);
                return;
            }
            _ => return, // string arrays (StrArray): not supported
        };
        let n = e.num(self.num);
        let f: fn(f64, f64) -> f64 = match self.mode {
            0 => |x, y| x + y,
            1 => |x, y| x - y,
            2 => |x, y| x * y,
            3 => |x, y| x / y,
            4 => |x, y| x % y,
            5 => js_min,
            _ => js_max,
        };
        let r: Vec<f64> = a.iter().map(|&x| f(x, n)).collect();
        let len = r.len() as f64;
        e.set(self.out, Value::Arr(Rc::new(r)));
        e.set_num(self.out_length, len);
    }
}

impl Op for ArrayMath {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.func {
            let f = e.get(self.func).as_str();
            if let Some(i) = ["+", "-", "*", "/", "%", "min", "max"].iter().position(|m| *m == f) {
                self.mode = i as u8;
            }
        }
        self.update(e);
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

// Ops.Array.ArrayLength_v2 -----------------------------------------------------------------------

struct ArrayLengthV2 {
    arr: PortId,
    len: PortId,
}

pub fn array_length_v2(b: &mut Builder) -> Box<dyn Op> {
    Box::new(ArrayLengthV2 { arr: b.in_array("array"), len: b.out_number("length") })
}

impl Op for ArrayLengthV2 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let l = match e.get(self.arr) {
            Value::Arr(a) => a.len(),
            Value::Obj(o) => o.downcast_ref::<StrArray>().map_or(0, |s| s.0.len()),
            _ => 0,
        };
        e.set(self.len, Value::Num(l as f64));
    }
}

// Ops.Array.ArraySum (adds Value to every element) -----------------------------------------------

struct ArraySum {
    arr: PortId,
    value: PortId,
    out: PortId,
}

pub fn array_sum(b: &mut Builder) -> Box<dyn Op> {
    let op = ArraySum { arr: b.in_array("In"), value: b.in_float("Value", 1.0), out: b.out_array("Result") };
    b.e.set(op.out, Value::Arr(Rc::new(vec![])));
    Box::new(op)
}

impl Op for ArraySum {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let Value::Arr(arr) = e.get(self.arr).clone() else { return };
        let add = e.num(self.value);
        e.set(self.out, Value::Arr(Rc::new(arr.iter().map(|x| x + add).collect())));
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

// Ops.Array.MapRangeArray ------------------------------------------------------------------------

struct MapRangeArray {
    arr: PortId,
    old_min: PortId,
    old_max: PortId,
    new_min: PortId,
    new_max: PortId,
    easing: PortId,
    result: PortId,
    ease: u8,
}

pub fn map_range_array(b: &mut Builder) -> Box<dyn Op> {
    let arr = b.in_array("array");
    // inFloat(name) followed by .set(): 0, 1, -1, 1
    let old_min = b.in_float("old min", 0.0);
    let old_max = b.in_float("old max", 1.0);
    let new_min = b.in_float("new min", -1.0);
    let new_max = b.in_float("new max", 1.0);
    let easing = b.in_string("Easing", "Linear");
    let result = b.out_array("result");
    let mut op = MapRangeArray { arr, old_min, old_max, new_min, new_max, easing, result, ease: 0 };
    op.exec(b.e);
    Box::new(op)
}

impl MapRangeArray {
    fn exec(&mut self, e: &mut Engine) {
        let a = match e.get(self.arr) {
            Value::Arr(a) if !a.is_empty() => a.clone(),
            _ => {
                e.set(self.result, Value::Arr(Rc::new(vec![])));
                return;
            }
        };
        let (o_min, o_max, n_min, n_max) = (e.num(self.old_min), e.num(self.old_max), e.num(self.new_min), e.num(self.new_max));
        let out = a.iter().map(|&x| {
            if x >= o_max.max(o_min) {
                return n_max;
            }
            if x <= o_max.min(o_min) {
                return n_min;
            }
            let (old_lo, old_hi) = (o_min.min(o_max), o_min.max(o_max));
            let (new_lo, new_hi) = (n_min.min(n_max), n_min.max(n_max));
            let portion = if old_lo != o_min { (old_hi - x) * (new_hi - new_lo) / (old_hi - old_lo) } else { (x - old_lo) * (new_hi - new_lo) / (old_hi - old_lo) };
            let r = if new_lo != n_min { new_hi - portion } else { portion + new_lo };
            match self.ease {
                1 => {
                    let t = ((r - n_min) / (n_max - n_min)).min(1.0).max(0.0);
                    n_min + t * t * (3.0 - 2.0 * t) * (n_max - n_min)
                }
                2 => {
                    let t = ((r - n_min) / (n_max - n_min)).min(1.0).max(0.0);
                    n_min + t * t * t * (t * (t * 6.0 - 15.0) + 10.0) * (n_max - n_min)
                }
                _ => r,
            }
        }).collect();
        e.set(self.result, Value::Arr(Rc::new(out)));
    }
}

impl Op for MapRangeArray {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.easing {
            self.ease = match e.get(self.easing).as_str().as_str() {
                "Smoothstep" => 1,
                "Smootherstep" => 2,
                _ => 0,
            };
        }
        self.exec(e);
    }
}

// Ops.Array.StringToArray_v3 ----------------------------------------------------------------------------
// "Auto" makes numeric items numbers and keeps the rest strings. A mixed array has no native form: it becomes
// a string array (the numbers printed as JavaScript does), all-numeric results a number array.

fn is_numeric(s: &str) -> bool {
    // CABLES.isNumeric: !isNaN(parseFloat(n)) && isFinite(n)
    !super::vars::parse_float(s).is_nan() && js_number(s).is_finite()
}

pub fn string_to_array_v3(b: &mut Builder) -> Box<dyn Op> {
    use super::mathx::{func, Ev, P::*};
    let ports = [
        S("text", "1,2,3"), S("Separator", ","), S("Custom Separator", ""), S("Line Breaks", "Separator"), S("Type", "Auto"),
        B("Trim", true), B("Replace Nan", true), F("Replace Nan Value", -1.0), OA("array"), OT("Parsed"), ON("length", 0.0),
    ];
    func(b, &ports, true, |c, ev| {
        if !matches!(ev, Ev::Init | Ev::Change(_)) {
            return;
        }
        let text = c.s(0);
        if text.is_empty() {
            c.setv(8, Value::Arr(Rc::new(vec![])));
            c.set(10, 0.0);
            return;
        }
        let trim = c.b(5);
        let text = if trim { js_trim(&text).to_string() } else { text.to_string() };
        let sep = match c.s(1).as_str() {
            "Line Break" => "\n".to_string(),
            "Tab" => "\t".to_string(),
            "Custom" => c.s(2).to_string(),
            s => s.to_string(),
        };
        let mut r = js_split(&text, &sep);
        if c.s(3) == "Separator" {
            r = js_split(&r.join("\n"), "\n");
        }
        if r.last().is_some_and(|s| s.is_empty()) {
            r.pop();
        }
        c.set(10, r.len() as f64);
        if trim {
            for s in &mut r {
                *s = js_trim(s).to_string();
            }
        }
        let v = match c.s(4).as_str() {
            "Numbers" => {
                let (repl, nan) = (c.b(6), c.n(7));
                Value::Arr(Rc::new(
                    r.iter()
                        .map(|s| {
                            let n = js_number(s);
                            // isNumeric(Number) is false for NaN and infinities
                            if repl && !n.is_finite() { nan } else { n }
                        })
                        .collect(),
                ))
            }
            "Strings" => Value::Obj(Rc::new(StrArray(r))),
            _ => {
                if r.iter().all(|s| is_numeric(s)) {
                    Value::Arr(Rc::new(r.iter().map(|s| js_number(s)).collect()))
                } else {
                    Value::Obj(Rc::new(StrArray(r.iter().map(|s| if is_numeric(s) { js_number_to_string(js_number(s)) } else { s.clone() }).collect())))
                }
            }
        };
        c.setv(8, v);
        c.trig(9);
    })
}

// Ops.Array.ArrayMerge_v3 ---------------------------------------------------------------------------------------
// Any input change: the arrays of the linked inputs, in port order, joined (setRef: always passed on).

struct ArrayMergeV3 {
    arrs: Vec<PortId>,
    out: PortId,
    len: PortId,
}

pub fn array_merge_v3(b: &mut Builder) -> Box<dyn Op> {
    let arrs = (0..8).map(|i| b.in_array(&format!("Array {}", i))).collect();
    let out = b.out_array("Result");
    let len = b.out_number("Array length");
    Box::new(ArrayMergeV3 { arrs, out, len })
}

impl Op for ArrayMergeV3 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let mut r = vec![];
        for &p in &self.arrs {
            if let Value::Arr(a) = e.get(p) {
                r.extend_from_slice(a);
            }
        }
        let n = r.len() as f64;
        set_array_twice(e, self.out, Value::Arr(Rc::new(r)));
        e.set(self.len, Value::Num(n));
    }
}

// Ops.Gl.ArrayToTexture_v2 --------------------------------------------------------------------------------------
// On Update, when a port changed since the last build: the array's numbers as pixels (MONO: one per pixel, grey;
// RGB / RGBA: 3 / 4 per pixel), index 0 at the bottom left (initFromData, no flip). 8 bit formats take value*255
// truncated to a byte like a Uint8Array store (modulo 256), float formats the value. Fill Up repeats the array
// over the whole texture. A new texture when the size or settings change, else new data in the same one (never
// the shared empty texture an error put out).

struct ArrayToTextureV2 {
    exe: PortId,
    arr: PortId,
    stride: PortId,
    size_type: PortId,
    width: PortId,
    height: PortId,
    fill_up: PortId,
    flip: PortId,
    pixel: PortId,
    filter: PortId,
    wrap: PortId,
    next: PortId,
    tex: PortId,
    out_w: PortId,
    out_h: PortId,
    needs_update: bool,
}

pub fn array_to_texture_v2(b: &mut Builder) -> Box<dyn Op> {
    let exe = b.in_trigger("Update");
    let arr = b.in_array("array");
    let stride = b.in_string("Source Structure", "RGBA");
    let size_type = b.in_string("Size", "Manual");
    let width = b.in_float("width", 32.0);
    let height = b.in_float("height", 32.0);
    let fill_up = b.in_bool("Fill Up", false);
    let flip = b.in_bool("Flip", false);
    let pixel = b.in_string("Pixel Format", "RGBA 32bit float");
    let filter = b.in_string("Filter", "nearest");
    let wrap = b.in_string("Wrap", "repeat");
    let next = b.out_trigger("Next");
    let tex = b.out_texture("Texture out");
    let out_w = b.out_number("Tex Width");
    let out_h = b.out_number("Tex Height");
    Box::new(ArrayToTextureV2 { exe, arr, stride, size_type, width, height, fill_up, flip, pixel, filter, wrap, next, tex, out_w, out_h, needs_update: true })
}

impl ArrayToTextureV2 {
    /// false: error (no texture data; the empty texture goes out and Next is not triggered)
    fn build(&mut self, e: &mut Engine) -> bool {
        use crate::texture::{Filter, PixelFormat, Texture, Wrap};
        let max = e.cgl.max_tex_size as f64;
        let mut w = e.limit("ArrayToTexture width", e.num(self.width).trunc(), max);
        let mut h = e.limit("ArrayToTexture height", e.num(self.height).trunc(), max);
        let stride = match e.get(self.stride).as_str().as_str() {
            "RGBA" => 4,
            "MONO" => 1,
            _ => 3,
        };
        let pixel = e.get(self.pixel).as_str().to_string();
        let is_fp = pixel.contains("float");
        let data = match e.get(self.arr) {
            Value::Arr(a) => Some(a.clone()),
            _ => None,
        };
        let data = match data {
            Some(d) if w > 0.0 && h > 0.0 => d,
            _ => {
                let t = e.cgl.empty_texture();
                e.set_texture(self.tex, Some(t));
                return false;
            }
        };
        match e.get(self.size_type).as_str().as_str() {
            "Square" => {
                w = (data.len() as f64 / stride as f64).sqrt().ceil();
                h = w;
            }
            "Row" => {
                w = data.len() as f64 / stride as f64;
                h = 1.0;
            }
            "Column" => {
                h = data.len() as f64 / stride as f64;
                w = 1.0;
            }
            _ => {}
        }
        let (wi, hi) = (w as usize, h as usize);
        let n_px = wi * hi;
        let mut px = vec![0f64; n_px * 4];
        let mut num = (data.len() as f64 / stride as f64).ceil() as usize;
        if e.bool(self.fill_up) {
            num = n_px;
        }
        // a Uint8Array store: ToUint8 (modulo 256), a Float32Array store: the value; writes past the end are dropped
        let store = |v: f64| if is_fp { v } else if v.is_finite() { (v.trunc() as i64).rem_euclid(256) as f64 } else { 0.0 };
        let len = data.len();
        for i in 0..num {
            for j in 0..stride {
                let k = i * 4 + j;
                if k >= px.len() || len == 0 {
                    continue;
                }
                let v = data[(i * stride + j) % len];
                px[k] = store(if is_fp { v } else { v * 255.0 });
            }
            if i * 4 + 3 < px.len() {
                if stride == 1 {
                    px[i * 4 + 1] = px[i * 4];
                    px[i * 4 + 2] = px[i * 4];
                }
                if stride != 4 {
                    px[i * 4 + 3] = if is_fp { 1.0 } else { 255.0 };
                }
            }
        }
        if e.bool(self.flip) {
            let n = px.len();
            let mut f = vec![0f64; n];
            for i in (0..n).step_by(4) {
                f[n - i - 4..n - i].copy_from_slice(&px[i..i + 4]);
            }
            px = f;
        }
        let filter = match e.get(self.filter).as_str().as_str() {
            "linear" => Filter::Linear,
            "mipmap" => Filter::Mipmap,
            _ => Filter::Nearest,
        };
        let wrap = match e.get(self.wrap).as_str().as_str() {
            "mirrored repeat" => Wrap::MirroredRepeat,
            "clamp to edge" => Wrap::ClampToEdge,
            _ => Wrap::Repeat,
        };
        let format = PixelFormat::from_str(&pixel);
        let g = e.cgl.gl;
        // the same texture with new data while its size and settings stay
        let empty = e.cgl.empty_texture();
        let same = e.texture(self.tex).filter(|t| !Rc::ptr_eq(t, &empty) && t.width == wi as i32 && t.height == hi as i32 && t.format == format && t.filter == filter && t.wrap == wrap && t.target == crate::gl::TEXTURE_2D);
        let t = if let Some(t) = same {
            if format == PixelFormat::Rgba8 {
                t.upload(&px.iter().map(|&v| v as u8).collect::<Vec<u8>>());
            } else {
                t.upload_f32(&px.iter().map(|&v| v as f32).collect::<Vec<f32>>());
            }
            t
        } else if format == PixelFormat::Rgba8 {
            let bytes: Vec<u8> = px.iter().map(|&v| v as u8).collect();
            Texture::new(&g, wi as i32, hi as i32, filter, wrap, format, Some(&bytes))
        } else {
            let f: Vec<f32> = px.iter().map(|&v| v as f32).collect();
            Texture::from_f32(&g, wi as i32, hi as i32, filter, wrap, format, &f)
        };
        e.set(self.out_w, Value::Num(w));
        e.set(self.out_h, Value::Num(h));
        e.set_texture(self.tex, Some(t));
        true
    }
}

impl Op for ArrayToTextureV2 {
    fn changed(&mut self, _e: &mut Engine, _p: PortId) {
        self.needs_update = true;
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p != self.exe {
            return;
        }
        if !self.needs_update {
            e.trigger(self.next);
            return;
        }
        if !self.build(e) {
            return;
        }
        self.needs_update = false;
        e.trigger(self.next);
    }
}
