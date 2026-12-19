use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn simple_moving_average(b: &mut Builder) -> Box<dyn Op> {
    let mut buffer: Vec<Option<f64>> = vec![];
    let mut index = 0usize;
    let op = func(b, &[F("Value", 0.0), F("Number of Values", 10.0), ON("Result", 0.0)], true, move |c, ev| {
        if ev == Ev::Init || ev.changed(&[1]) {
            if ev == Ev::Init {
                let p = c.port(0);
                c.e.ports[p].change_always = true; // val.changeAlways
            }
            let n = c.n(1).floor().abs();
            buffer = vec![None; if n.is_finite() { n as usize } else { 0 }];
            index = 0;
        } else if ev.changed(&[0]) {
            index += 1;
            if index >= buffer.len() {
                index = 0;
            }
            if let Some(slot) = buffer.get_mut(index) {
                *slot = Some(c.n(0));
            }
            let vals: Vec<f64> = buffer.iter().flatten().copied().collect();
            let avg = vals.iter().sum::<f64>() / vals.len() as f64;
            // `avg / divide || 1`
            c.set(2, if avg == 0.0 || avg.is_nan() { 1.0 } else { avg });
        }
    });
    op
}
