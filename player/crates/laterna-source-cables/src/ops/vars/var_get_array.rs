use crate::engine::{Builder, Engine, Op, OpId, PortId, Value, VarListener, var_key};
use super::var_get::var_get;
use super::var_type::{VarType, var_name_port};

pub fn var_get_array_v2(b: &mut Builder) -> Box<dyn Op> {
    var_get(b, VarType::Array)
}

// Ops.Vars.VarGetArray (v1)
struct VarGetArray {
    op: OpId,
    name: PortId,
    out: PortId,
    var: Option<usize>,
    listener: Option<u64>,
}

pub fn var_get_array(b: &mut Builder) -> Box<dyn Op> {
    let name = var_name_port(b);
    let out = b.out_array("Array");
    b.on_variables_changed();
    let mut op = VarGetArray { op: b.op, name, out, var: None, listener: None };
    op.init_var(b.e);
    Box::new(op)
}

impl VarGetArray {
    /// init(): unlike the wrapper it leaves the output alone when the variable is missing
    fn init_var(&mut self, e: &mut Engine) {
        if self.var.is_some() {
            if let Some(l) = self.listener.take() {
                e.var_off(l);
            }
        }
        self.var = e.get_var(&var_key(e.get(self.name)));
        if let Some(var) = self.var {
            self.listener = Some(e.var_on(var, VarListener::Op(self.op)));
            let v = e.var_value(var).clone();
            e.set(self.out, v);
        }
    }
}

impl Op for VarGetArray {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.name {
            self.init_var(e);
        }
    }
    fn variables_changed(&mut self, e: &mut Engine) {
        self.init_var(e);
    }
    fn var_changed(&mut self, e: &mut Engine, _listener: u64, v: &Value) {
        e.set(self.out, v.clone());
    }
}
