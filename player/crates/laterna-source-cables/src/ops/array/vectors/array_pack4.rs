use std::rc::Rc;
use crate::engine::{Builder, Engine, Op, PortId, Value};

/// Ops.Array.ArrayPack4
struct ArrayPack4 {
    ins: [PortId; 4],
    trigger: PortId,
    out: PortId,
    len: PortId,
    needs_calc: bool,
}

pub fn array_pack4(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Trigger in");
    let ins = ["Array 1", "Array 2", "Array 3", "Array 4"].map(|n| b.in_array(n));
    let trigger = b.out_trigger("Trigger out");
    let out = b.out_array("Array out");
    let len = b.out_number("Array length");
    Box::new(ArrayPack4 { ins, trigger, out, len, needs_calc: true })
}

impl Op for ArrayPack4 {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if self.ins.contains(&p) {
            self.needs_calc = true;
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let a: Vec<Option<Rc<Vec<f64>>>> = self.ins.iter().map(|p| if let Value::Arr(a) = e.get(*p) { Some(a.clone()) } else { None }).collect();
        if a.iter().all(|x| x.is_none()) {
            e.set(self.out, Value::None);
            return;
        }
        if self.needs_calc {
            let n = a.iter().flatten().next().map(|x| x.len()).unwrap();
            let empty = Rc::new(vec![0.0; n]);
            let a: Vec<Rc<Vec<f64>>> = a.into_iter().map(|x| x.unwrap_or_else(|| empty.clone())).collect();
            if a.iter().any(|x| x.len() != a[0].len()) {
                e.set_num(self.len, 0.0);
                return;
            }
            // arr.length = array1.length, then four entries per index (the array grows to 4x)
            let mut r = vec![0.0; a[0].len() * 4];
            for i in 0..a[0].len() {
                for k in 0..4 {
                    r[i * 4 + k] = a[k][i];
                }
            }
            let l = r.len();
            self.needs_calc = false;
            e.set(self.out, Value::Arr(Rc::new(r)));
            e.set_num(self.len, l as f64);
        }
        e.trigger(self.trigger);
    }
}
