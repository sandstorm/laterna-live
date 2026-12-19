
/// outBoolNum.set(b): b ? 1 : 0
pub(crate) fn bool_num(b: bool) -> f64 {
    if b { 1.0 } else { 0.0 }
}
