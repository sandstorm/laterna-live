use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.Number.DelayedNumber: a value change becomes visible `Delay` s later (free timer), through a CABLES.Anim
/// with absolute easing; Update outputs the anim's value now
pub fn delayed_number(b: &mut Builder) -> Box<dyn Op> {
    let mut keys: Vec<(f64, f64)> = vec![];
    // Anim.getValue with absolute easing
    fn get(keys: &[(f64, f64)], t: f64) -> f64 {
        let Some(last) = keys.last() else { return 0.0 };
        if t > last.0 {
            return last.1;
        }
        if t < keys[0].0 {
            return keys[0].1;
        }
        keys.iter().rev().find(|k| t >= k.0).map_or(keys[0].1, |k| k.1)
    }
    fn set(keys: &mut Vec<(f64, f64)>, t: f64, v: f64) {
        if keys.last().is_none_or(|l| t <= l.0) {
            if let Some(k) = keys.iter_mut().find(|k| k.0 == t) {
                k.1 = v;
                return;
            }
        }
        keys.push((t, v));
        keys.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    func(b, &[T("Update"), F("Value", 0.0), F("Delay", 0.5), ON("Result", 0.0), B("Clear on Change", false)], false, move |c, ev| match ev {
        Ev::Trigger(0) => {
            let v = get(&keys, c.e.free_timer());
            c.set(3, if v.is_nan() { 0.0 } else { v }); // || 0
        }
        Ev::Change(1) => {
            let t = c.e.free_timer();
            if c.b(4) {
                // anim.clear(t): keep the current value as the only key (time 0: no key)
                let v = if t != 0.0 { get(&keys, t) } else { 0.0 };
                keys.clear();
                if t != 0.0 {
                    set(&mut keys, t, v);
                }
            }
            let (d, v) = (c.n(2), c.n(1));
            set(&mut keys, t + d, v);
            let last_key = keys.iter().rposition(|k| k.0 < t).unwrap_or(0);
            if last_key > 2 {
                keys.drain(0..last_key);
            }
        }
        _ => {}
    })
}
