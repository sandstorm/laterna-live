
/// parseInt(s, 16): the longest prefix of hex digits, NaN if there is none
pub(super) fn parse_hex(s: &str) -> f64 {
    let digits: String = s.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
    if digits.is_empty() { f64::NAN } else { i64::from_str_radix(&digits, 16).map(|v| v as f64).unwrap_or(f64::NAN) }
}

/// String.prototype.substring on ASCII
pub(super) fn substring(s: &str, a: usize, b: usize) -> &str {
    let (a, b) = (a.min(s.len()), b.min(s.len()));
    &s[a..b]
}
