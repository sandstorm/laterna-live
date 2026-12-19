use crate::engine::{Builder, Op, Value};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::{Cx, Ev, func};
use crate::ops::js::js_store;

pub fn array_set_number_v3(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), F("Index", 0.0), F("Number", 1.0), OA("Result")], false, |c, ev| {
        if !ev.changed(&[0, 1, 2]) { return; }
        let Some(a) = nums(c, 0) else { return c.setv(3, Value::None) };
        let (idx, v) = (c.n(1), c.n(2));
        c.set_arr(3, a.iter().enumerate().map(|(i, x)| if idx == i as f64 { v } else { *x }).collect());
    })
}

/// Ops.Array.ArraySetNumber: the copy is taken once (or on Reset); after the first Execute the input
/// no longer resets it
pub fn array_set_number(b: &mut Builder) -> Box<dyn Op> {
    let mut arr: Vec<f64> = vec![];
    let mut has_out = false;
    let mut listen = true;
    func(b, &[T("Execute"), A("Array"), F("Index", 0.0), F("Number", 1.0), T("Reset"), OT("Next"), OA("Result")], false, move |c, ev| {
        let copy = |c: &mut Cx, arr: &mut Vec<f64>, has_out: &mut bool, force: bool| {
            let Some(a) = nums(c, 1) else { return };
            if force || !*has_out {
                *arr = a.to_vec();
                c.setv(6, Value::None);
                c.set_arr(6, arr.clone());
                *has_out = true;
            }
        };
        match ev {
            Ev::Trigger(4) => copy(c, &mut arr, &mut has_out, true),
            Ev::Change(1) if listen => copy(c, &mut arr, &mut has_out, false),
            Ev::Trigger(0) => {
                let Some(a) = nums(c, 1) else { return };
                arr.resize(a.len(), f64::NAN);
                let idx = c.n(2).floor();
                if idx >= 0.0 { js_store(&mut arr, idx, c.n(3)); }
                listen = false;
                c.setv(6, Value::None);
                c.set_arr(6, arr.clone());
                has_out = true;
                c.trig(5);
            }
            _ => {}
        }
    })
}
