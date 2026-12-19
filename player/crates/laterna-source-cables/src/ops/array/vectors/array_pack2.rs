use crate::engine::{Builder, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.Array.ArrayPack2
pub fn array_pack2(b: &mut Builder) -> Box<dyn Op> {
    let mut needs = true;
    let mut arr: Vec<f64> = vec![];
    func(b, &[T("Trigger in"), A("Array 1"), A("Array 2"), OT("Trigger out"), OA("Array out"), ON("Array length", 0.0)], false, move |c, ev| match ev {
        Ev::Change(1 | 2) => needs = true,
        Ev::Trigger(0) => {
            let (a1, a2) = (c.arr(1), c.arr(2));
            if a1.is_none() && a2.is_none() {
                c.setv(4, Value::None);
                return;
            }
            if needs {
                let n = a1.as_ref().or(a2.as_ref()).map_or(0, |a| a.len());
                let zeros = vec![0.0; n];
                let a1: Vec<f64> = a1.map_or_else(|| zeros.clone(), |a| a.to_vec());
                let a2: Vec<f64> = a2.map_or(zeros, |a| a.to_vec());
                if a1.len() != a2.len() {
                    return;
                }
                // arr.length = array1.length, then written up to 2 * length
                arr.resize(a1.len(), 0.0);
                for i in 0..a1.len() {
                    if i * 2 + 1 >= arr.len() {
                        arr.resize(i * 2 + 2, 0.0);
                    }
                    arr[i * 2] = a1[i];
                    arr[i * 2 + 1] = a2[i];
                }
                needs = false;
                let l = arr.len() as f64;
                c.set_arr(4, arr.clone());
                c.set(5, l);
            }
            c.trig(3);
        }
        _ => {}
    })
}
