use crate::engine::{Builder, Engine, Op, PortId};

struct Sine {
    value: PortId,
    phase: PortId,
    freq: PortId,
    amp: PortId,
    asine: PortId,
    out: PortId,
}

pub fn sine(b: &mut Builder) -> Box<dyn Op> {
    Box::new(Sine {
        value: b.in_float("value", 0.0),
        phase: b.in_float("phase", 0.0),
        freq: b.in_float("frequency", 1.0),
        amp: b.in_float("amplitude", 1.0),
        asine: b.in_bool("asine", false),
        out: b.out_number("result"),
    })
}

impl Op for Sine {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.asine {
            return; // only switches the function; the next value change uses it
        }
        let x = e.num(self.value) * e.num(self.freq) + e.num(self.phase);
        let y = if e.bool(self.asine) { x.asin() } else { x.sin() };
        e.set_num(self.out, e.num(self.amp) * y);
    }
}
