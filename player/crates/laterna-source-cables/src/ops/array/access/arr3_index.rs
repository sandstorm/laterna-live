use crate::engine::Value;
use crate::ops::array::util::StrArray;

/// `arr[i]` of a JS array port value (numbers or strings); None = undefined.
pub(super) fn arr3_index(v: &Value, i: f64) -> Option<Value> {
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
