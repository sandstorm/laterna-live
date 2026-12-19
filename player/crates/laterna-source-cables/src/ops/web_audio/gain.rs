use crate::engine::{Builder, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::func;
use super::audio_nodes::{node_of, node_value};

pub fn gain(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[O("audio in"), F("gain", 1.0), B("Mute", false), OO("audio out")], false, |c, ev| {
        if !ev.changed(&[0, 1, 2]) {
            return;
        }
        match node_of(&c.v(0)) {
            Some(n) => {
                let g = n.gain * if c.b(2) { 0.0 } else { c.n(1) };
                c.setv(3, node_value(n.input.clone(), g));
            }
            None => c.setv(3, Value::None),
        }
    })
}
