//! Ops.Array.ArrayPack3

use std::rc::Rc;
use crate::engine::{Builder, Engine, Op, PortId, Value};

struct ArrayPack3 {
    exe: PortId,
    arrs: [PortId; 3],
    next: PortId,
    out: PortId,
    num: PortId,
    len: PortId,
    needs_calc: bool,
    /// emptyArray: grows, never shrinks
    empty_len: usize,
}

pub fn array_pack3(b: &mut Builder) -> Box<dyn Op> {
    let exe = b.in_trigger("Trigger in");
    let arrs = [b.in_array("Array 1"), b.in_array("Array 2"), b.in_array("Array 3")];
    let next = b.out_trigger("Trigger out");
    let out = b.out_array("Array out");
    let num = b.out_number("Num Points");
    let len = b.out_number("Array length");
    Box::new(ArrayPack3 { exe, arrs, next, out, num, len, needs_calc: true, empty_len: 0 })
}

impl Op for ArrayPack3 {
    fn changed(&mut self, _e: &mut Engine, _p: PortId) {
        self.needs_calc = true;
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p != self.exe {
            return;
        }
        let get = |e: &Engine, p: PortId| match e.get(p) {
            Value::Arr(a) => Some(a.clone()),
            _ => None,
        };
        let mut a = self.arrs.map(|p| get(e, p));
        if a.iter().all(|x| x.is_none()) {
            e.set(self.out, Value::None);
            e.set_num(self.num, 0.0);
            return;
        }
        if self.needs_calc {
            if a.iter().any(|x| x.is_none()) {
                let arrlen = a.iter().flatten().next().map_or(0, |x| x.len());
                if self.empty_len != arrlen {
                    self.empty_len = self.empty_len.max(arrlen);
                }
                let empty = Rc::new(vec![0.0; self.empty_len]);
                for x in a.iter_mut() {
                    if x.is_none() {
                        *x = Some(empty.clone());
                    }
                }
            }
            let [a1, a2, a3] = a.map(|x| x.unwrap());
            if a1.len() != a2.len() || a2.len() != a3.len() {
                return; // "Arrays do not have the same length !"
            }
            let mut arr = Vec::with_capacity(a1.len() * 3);
            for i in 0..a1.len() {
                arr.extend([a1[i], a2[i], a3[i]]);
            }
            self.needs_calc = false;
            let n = arr.len();
            e.set(self.out, Value::Arr(Rc::new(arr)));
            e.set_num(self.num, n as f64 / 3.0);
            e.set_num(self.len, n as f64);
        }
        e.trigger(self.next);
    }
}
