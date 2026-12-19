//! JavaScript semantics the ports need: number to string and back, Math.round / min / max, ToInt32, string splitting and trimming.

use crate::engine::MAX_ELEMENTS;

/// JavaScript WhiteSpace + LineTerminator (what `\s` and String.prototype.trim strip).
fn js_space(c: char) -> bool {
    matches!(c, '\u{9}'..='\u{d}' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}

pub(crate) fn js_trim(s: &str) -> &str {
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
pub(crate) fn js_split(s: &str, sep: &str) -> Vec<String> {
    if sep.is_empty() {
        return s.chars().map(String::from).collect();
    }
    s.split(sep).map(String::from).collect()
}

/// Math.min / Math.max: NaN wins; -0 is smaller than +0.
pub(crate) fn js_min_signed_zero(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else {
        a.min(b)
    }
}

pub(crate) fn js_max_signed_zero(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_positive() { a } else { b }
    } else {
        a.max(b)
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
        assert_eq!(js_min_signed_zero(0.0, -0.0).to_bits(), (-0.0f64).to_bits());
        assert!(js_max_signed_zero(1.0, f64::NAN).is_nan());
    }
}

/// JavaScript parseFloat: the longest numeric prefix after leading whitespace.
pub(crate) fn parse_float(s: &str) -> f64 {
    let t = s.trim_start();
    let b = t.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    if t[i..].starts_with("Infinity") {
        return if b.first() == Some(&b'-') { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    let digits = |i: &mut usize| {
        let s = *i;
        while *i < b.len() && b[*i].is_ascii_digit() {
            *i += 1;
        }
        *i - s
    };
    let mut n = digits(&mut i);
    if i < b.len() && b[i] == b'.' {
        let mut j = i + 1;
        let f = digits(&mut j);
        if n + f > 0 {
            i = j;
            n += f;
        }
    }
    if n == 0 {
        return f64::NAN;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut j = i + 1;
        if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
            j += 1;
        }
        if digits(&mut j) > 0 {
            i = j;
        }
    }
    t[..i].parse().unwrap_or(f64::NAN)
}

/// JavaScript Math.min / Math.max: NaN wins (Rust's f64::min/max ignore NaN).
pub(crate) fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) }
}

pub(crate) fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}

/// JavaScript Math.round: halves round towards +Infinity.
pub(crate) fn js_round(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn js_round_matches_math_round() {
        assert_eq!(js_round(2.5), 3.0);
        assert_eq!(js_round(-2.5), -2.0);
        assert_eq!(js_round(-2.6), -3.0);
        assert_eq!(js_round(0.49999999999999994), 0.0);
        assert_eq!(js_round(1.234 * 100.0) / 100.0, 1.23);
    }
    #[test]
    fn parse_float_prefix() {
        assert_eq!(parse_float("  1.5abc"), 1.5);
        assert_eq!(parse_float("-.5e1x"), -5.0);
        assert_eq!(parse_float("3."), 3.0);
        assert_eq!(parse_float("1e"), 1.0);
        assert!(parse_float("abc").is_nan());
        assert!(parse_float("").is_nan());
        assert_eq!(parse_float("-Infinity"), f64::NEG_INFINITY);
    }
}

/// `arr[i] = v` on a JavaScript array: grows with holes (NaN here); negative / NaN indices are no elements
pub(crate) fn js_store(a: &mut Vec<f64>, i: f64, v: f64) {
    if !(i >= 0.0) || i.fract() != 0.0 || i >= MAX_ELEMENTS {
        return;
    }
    let i = i as usize;
    if i >= a.len() {
        a.resize(i + 1, f64::NAN);
    }
    a[i] = v;
}

/// arr[i] for a JavaScript index (fractional / negative / out of range: undefined)
pub(crate) fn js_at(a: &[f64], i: f64) -> Option<f64> {
    if i >= 0.0 && i.fract() == 0.0 && (i as usize) < a.len() { Some(a[i as usize]) } else { None }
}

/// JavaScript ToInt32 (for `x & 1`)
pub fn to_int32(x: f64) -> i32 {
    if !x.is_finite() {
        return 0;
    }
    (x.trunc().rem_euclid(4294967296.0) as u64 as u32) as i32
}

/// Math.round as floor(x + 0.5): differs from `js_round` for 0.49999999999999994 and odd numbers above 2^52
pub(crate) fn round_half_up(x: f64) -> f64 {
    (x + 0.5).floor()
}
