//! Ops.Cables.Function (saved as Ops.Patch.Function by older patches)

use crate::engine::{Builder, Dir, Engine, Kind, Op, OpId, PortId, Value, var_key};

struct Function {
    op: OpId,
    name: PortId,
    button: PortId,
    next: PortId,
}

pub fn function(b: &mut Builder) -> Box<dyn Op> {
    // a TYPE_VALUE port with string display; Port default 0.0
    let name = b.e.add_port(b.op, "Function Name", Dir::In, Kind::Value, Value::Num(0.0));
    Box::new(Function { op: b.op, name, button: b.in_trigger("trigger"), next: b.out_trigger("Next") })
}

impl Op for Function {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.name {
            // op.patch.config[name] = triggered (old names stay registered)
            let name = var_key(e.get(self.name));
            e.set_function(&name, self.op);
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.button {
            e.trigger(self.next);
        }
    }
    fn called(&mut self, e: &mut Engine, _args: &Value) {
        e.trigger(self.next);
    }
}
