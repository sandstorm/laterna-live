use std::rc::Rc;
use crate::engine::{Builder, Engine, Op, PortId, Value};

/// Ops.Array.ArrayPack: interleaves up to 8 arrays of equal length
pub fn array_pack(b: &mut Builder) -> Box<dyn Op> {
    let names = ["Array 0", "Array 1", "Array 2", "Array 3", "Array 4", "Array 5", "Array 6", "Array 7"];
    let out = b.out_array("Result");
    let ins: Vec<PortId> = names.iter().map(|n| b.in_array(n)).collect();
    Box::new(ArrayPack { ins, out })
}

struct ArrayPack {
    ins: Vec<PortId>,
    out: PortId,
}

impl Op for ArrayPack {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if !self.ins.contains(&p) {
            return;
        }
        let arrays: Vec<Rc<Vec<f64>>> = self.ins.iter().filter_map(|p| if let Value::Arr(a) = e.get(*p) { Some(a.clone()) } else { None }).collect();
        if arrays.is_empty() || arrays.iter().any(|a| a.len() != arrays[0].len()) {
            e.set(self.out, Value::None);
            return;
        }
        let mut r = Vec::with_capacity(arrays.len() * arrays[0].len());
        for j in 0..arrays[0].len() {
            for a in &arrays {
                r.push(a[j]);
            }
        }
        e.set(self.out, Value::Arr(Rc::new(r)));
    }
}
