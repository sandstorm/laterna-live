//! Ops.Anim.SineAnim

use crate::engine::{Builder, Engine, Op, PortId};

struct SineAnim {
    exe: PortId,
    mode: PortId,
    phase: PortId,
    freq: PortId,
    amp: PortId,
    out: PortId,
    result: PortId,
    cosine: bool,
    /// patch.freeTimer start (it plays from the patch constructor on)
    free_start: f64,
}

pub fn sine_anim(b: &mut Builder) -> Box<dyn Op> {
    let mut op = SineAnim {
        exe: b.in_trigger("exe"),
        mode: b.in_string("Mode", "Sine"),
        phase: b.in_float("phase", 0.0),
        freq: b.in_float("frequency", 1.0),
        amp: b.in_float("amplitude", 1.0),
        out: b.out_trigger("Trigger out"),
        result: b.out_number("result"),
        cosine: false,
        free_start: b.e.now,
    };
    op.exec(b.e);
    op.mode_changed(b.e);
    Box::new(op)
}

impl SineAnim {
    fn mode_changed(&mut self, e: &mut Engine) {
        match e.get(self.mode).as_str().as_str() {
            "Sine" => self.cosine = false,
            "Cosine" => self.cosine = true,
            _ => {}
        }
        self.exec(e);
    }
    fn exec(&mut self, e: &mut Engine) {
        // freeTimer.get(): 0 until the first frame updated it
        let t = if e.frame == 0 { 0.0 } else { e.now - self.free_start };
        let x = t * e.num(self.freq) + e.num(self.phase);
        let v = e.num(self.amp) * if self.cosine { x.cos() } else { x.sin() };
        e.set_num(self.result, v);
        e.trigger(self.out);
    }
}

impl Op for SineAnim {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.mode {
            self.mode_changed(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.exe {
            self.exec(e);
        }
    }
}
