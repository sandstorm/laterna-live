
/// Array.prototype.slice(start, end) indices
pub(super) fn js_slice(a: &[f64], start: f64, end: Option<f64>) -> Vec<f64> {
    let len = a.len() as f64;
    let rel = |x: f64| -> usize {
        let x = if x.is_nan() { 0.0 } else { x.trunc() };
        (if x < 0.0 { (len + x).max(0.0) } else { x.min(len) }) as usize
    };
    let (s, e) = (rel(start), end.map_or(a.len(), rel));
    if s >= e { vec![] } else { a[s..e].to_vec() }
}
