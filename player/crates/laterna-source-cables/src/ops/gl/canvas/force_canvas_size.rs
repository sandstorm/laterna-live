use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Cx, Ev, func};

/// Ops.Gl.ForceCanvasSize. The player renders at the output size (conformance: the reference's captured size, which
/// already is the forced one), so the op does not resize anything: it passes the trigger on and computes its
/// outputs like cables, with the output as the canvas' parent rect. Width/Height are set when the computed size
/// changes (cables: when it differs from the canvas, i.e. on the first trigger).
pub fn force_canvas_size(b: &mut Builder) -> Box<dyn Op> {
    let ports = [
        T("Trigger"), B("Active", true), S("Force", "Resolution"), B("Center In Parent", true), B("Scale to fit Parent", true),
        F("Set Width", 300.0), F("Set Height", 200.0), S("Aspect Ratio", "16:9"), F("Ratio", 0.0), S("Fill Parent", "Auto"),
        OT("Next"), ON("Width", 0.0), ON("Height", 0.0), ON("Margin Left", 0.0), ON("Margin Top", 0.0),
    ];
    fn preset(c: &mut Cx) {
        let r = match c.s(7).as_str() {
            "16:9" => 16.0 / 9.0,
            "4:3" => 4.0 / 3.0,
            "16:10" => 16.0 / 10.0,
            "21:9" => 21.0 / 9.0,
            "2:1" => 2.0,
            "1:1" => 1.0,
            "9:16" => 9.0 / 16.0,
            "1:2" => 0.5,
            "iPhoneXr Vert" => 9.0 / 19.5,
            _ => return,
        };
        c.set(8, r);
    }
    let mut last: Option<(f64, f64)> = None;
    func(b, &ports, false, move |c, ev| match ev {
        Ev::Change(2) => {
            if c.s(2) == "Aspect Ratio" {
                c.set(8, 100.0);
                preset(c);
            }
        }
        Ev::Change(7) => preset(c),
        Ev::Change(1 | 3 | 8) => {
            // removeStyles(): margins 0, size back to the parent's
            if ev != Ev::Change(1) || !c.b(1) {
                c.set(13, 0.0);
                c.set(14, 0.0);
            }
        }
        Ev::Trigger(0) => {
            if !c.b(1) {
                return c.trig(10);
            }
            let (pw, ph) = (c.e.cgl.width as f64, c.e.cgl.height as f64);
            let (mut w, mut h) = (c.n(5), c.n(6));
            let ratio = c.n(8);
            if c.s(2) != "Resolution" {
                match c.s(9).as_str() {
                    "Width" => {
                        w = pw;
                        h = w / ratio;
                    }
                    "Height" => {
                        h = ph;
                        w = h * ratio;
                    }
                    "Auto" => {
                        h = ph;
                        w = h * ratio;
                        if w > pw {
                            w = pw;
                            h = w / ratio;
                        }
                    }
                    "Both" => {
                        h = ph;
                        w = h * ratio;
                        if w < pw {
                            w = pw;
                            h = w / ratio;
                        }
                    }
                    _ => {}
                }
            }
            let (w, h) = (w.ceil(), h.ceil());
            if c.b(3) {
                c.set(13, (pw - w) / 2.0);
                c.set(14, (ph - h) / 2.0);
            } else {
                c.set(13, 0.0);
                c.set(14, 0.0);
            }
            if last != Some((w, h)) {
                last = Some((w, h));
                c.set(11, w);
                c.set(12, h);
            }
            c.trig(10);
        }
        _ => {}
    })
}
