//! Helpers shared by the array ops.

use crate::engine::{Engine, PortId, Value};
use crate::ops::func::Cx;
use std::rc::Rc;

//
// Ops.Array.ArrayMathArray, ArrayMultiply, ParseArray_v2, RandomNumbersArray3(_v2) and
// TransformArray3 were renamed or removed in cables after the public exports that use them were
// made; they are ported from the code bundled in those exports (conformance/legacy-ops holds the
// same code for the reference runtime).

/// A JavaScript array of strings (StringToArray / ParseArray with "Numbers" off). Array ports
/// carry it as `Value::Obj`; `Value::Arr` only holds numbers.
pub struct StrArray(pub Vec<String>);

/// Iterations of `for (i = 0; i < n; i++)` with a possibly fractional / NaN bound.
pub(crate) fn js_loop_count(n: f64) -> usize {
    if n > 0.0 { n.ceil().min(u32::MAX as f64) as usize } else { 0 }
}

/// `out.set(null); out.set(arr);`
pub(crate) fn set_array_twice(e: &mut Engine, out: PortId, v: Value) {
    e.set(out, Value::None);
    e.set(out, v);
}

/// the number array on port `i` (string arrays as JavaScript Number(s))
pub(crate) fn nums(c: &Cx, i: usize) -> Option<Rc<Vec<f64>>> {
    match c.v(i) {
        Value::Arr(a) => Some(a),
        Value::Obj(o) => o.downcast_ref::<StrArray>().map(|s| Rc::new(s.0.iter().map(|x| Value::Str(x.as_str().into()).num()).collect())),
        _ => None,
    }
}

/// `len` values in groups of `n`, the last group padded with NaN (writes past the end)
pub(crate) fn groups(a: &[f64], n: usize) -> impl Iterator<Item = Vec<f64>> + '_ {
    a.chunks(n).map(move |c| { let mut v = c.to_vec(); v.resize(n, f64::NAN); v })
}
