//! Ops.Color.HSBtoRGB

use crate::engine::{Builder, Engine, Op, PortId};

struct HsbToRgb {
    h: PortId,
    s: PortId,
    bri: PortId,
    out: [PortId; 3],
}

pub fn hsb_to_rgb(b: &mut Builder) -> Box<dyn Op> {
    let mut op = HsbToRgb {
        h: b.in_float("Hue", 0.0),
        s: b.in_float("Saturation", 1.0),
        bri: b.in_float("Brightness", 1.0),
        out: [b.out_number("R"), b.out_number("G"), b.out_number("B")],
    };
    op.changed(b.e, 0);
    Box::new(op)
}

impl Op for HsbToRgb {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let h = e.num(self.h);
        let hue = h - h.floor();
        let sat = e.num(self.s).clamp(0.0, 1.0);
        let bri = e.num(self.bri);
        let sector = hue * 6.0;
        let index = sector.floor();
        let fr = sector - index;
        let p = bri * (1.0 - sat);
        let q = bri * (1.0 - fr * sat);
        let t = bri * (1.0 - (1.0 - fr) * sat);
        let rgb = match index as i64 {
            1 => [q, bri, p],
            2 => [p, bri, t],
            3 => [p, q, bri],
            4 => [t, p, bri],
            5 => [bri, p, q],
            _ => [bri, t, p],
        };
        for (o, v) in self.out.iter().zip(rgb) {
            e.set_num(*o, v);
        }
    }
}
