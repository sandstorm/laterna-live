//! ConcatMulti_v2

use crate::engine::{Builder, Engine, Op, PortId};
use super::js_string::{js_string, set_str};

struct ConcatMultiV2 {
    strs: Vec<PortId>,
    spaces: PortId,
    newlines: PortId,
    out: PortId,
}

pub fn concat_multi_v2(b: &mut Builder) -> Box<dyn Op> {
    let strs = (0..8).map(|i| b.in_string(&format!("string {}", i), "")).collect();
    let spaces = b.in_bool("add spaces", false);
    let newlines = b.in_bool("new lines", false);
    b.hide(spaces);
    b.hide(newlines);
    let out = b.out_string("concat string");
    Box::new(ConcatMultiV2 { strs, spaces, newlines, out })
}

impl Op for ConcatMultiV2 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let space = e.get(self.spaces).truthy();
        let newlines = e.get(self.newlines).truthy();
        let mut s = String::new();
        let mut nl = "";
        for (i, &p) in self.strs.iter().enumerate() {
            let v = e.get(p);
            if !v.truthy() {
                continue;
            }
            if i > 0 && space {
                s.push(' ');
            }
            if i > 0 && newlines {
                nl = "\n"; // stays set for the following strings
            }
            s.push_str(nl);
            s.push_str(&js_string(v));
        }
        set_str(e, self.out, s);
    }
}
