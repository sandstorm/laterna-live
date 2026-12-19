use crate::engine::{Builder, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// No sound goes out (the input is live; playing it back would feed back): the op only reports a
/// running context.
pub fn audio_output_v2(b: &mut Builder) -> Box<dyn Op> {
    let ports = [O("Audio In"), F("Volume", 1.0), B("Mute", false), B("Show Audio Suspended Button", true), ON("Current Volume", 0.0), ON("Number Of Channels", 0.0), OS("Context State")];
    func(b, &ports, true, |c, ev| {
        if ev == Ev::Init {
            c.setv(6, Value::Str("running".into()));
            c.set(5, 2.0);
        }
        if ev == Ev::Init || ev.changed(&[1, 2]) {
            let v = if c.b(2) { 0.0 } else { c.n(1) };
            c.set(4, v);
        }
    })
}
