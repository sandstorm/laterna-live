use crate::engine::{Builder, Engine, PortId};

/// An inBool port as its onChange handler sees it. cables stores booleans as 0/1 (deSerialize
/// converts true/false), so `false` arriving on a port that holds 0 is no change; native ports
/// keep Bool and Num apart, so ops with side effects in onChange compare the numeric value.
pub(crate) struct BoolIn {
    pub(crate) port: PortId,
    pub(crate) last: f64,
}

impl BoolIn {
    pub(crate) fn new(b: &mut Builder, name: &str, v: bool) -> BoolIn {
        BoolIn { port: b.in_bool(name, v), last: v as i32 as f64 }
    }
    /// true when the port value really changed since the last call
    pub(crate) fn changed(&mut self, e: &Engine) -> bool {
        let v = e.num(self.port);
        if v == self.last {
            return false;
        }
        self.last = v;
        true
    }
}
