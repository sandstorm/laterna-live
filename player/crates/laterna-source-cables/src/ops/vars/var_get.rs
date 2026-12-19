//! Ops.Vars.VarGetNumber_v2 / VarGetString / VarGetArray_v2 (VarGetOpWrapper)

use crate::engine::{Builder, Engine, Op, OpId, PortId, Value, VarListener, var_key};
use super::var_type::{VarType, out_string, var_name_port};

struct VarGet {
    op: OpId,
    out: PortId,
    name: PortId,
    var: Option<usize>,
    listener: Option<u64>,
}

pub(super) fn var_get(b: &mut Builder, ty: VarType) -> Box<dyn Op> {
    let out = match ty {
        VarType::Number => b.out_number("Value"),
        VarType::String => out_string(b, "Value"),
        VarType::Array => b.out_array("Value"),
        VarType::Object => b.out_object("Value"),
        VarType::Texture => b.out_texture("Value"),
    };
    let name = var_name_port(b);
    b.on_variables_changed();
    if ty != VarType::Array {
        // "Assign to port" only rewires links in the editor
        let assign = b.in_trigger("Assign to port");
        b.hide(assign);
    }
    Box::new(VarGet { op: b.op, out, name, var: None, listener: None })
}

impl VarGet {
    /// _init: re-subscribe (the listener moves to the end of the variable's list) and output
    fn init_var(&mut self, e: &mut Engine) {
        if let Some(l) = self.listener.take() {
            e.var_off(l);
        }
        self.var = e.get_var(&var_key(e.get(self.name)));
        if let Some(var) = self.var {
            self.listener = Some(e.var_on(var, VarListener::Op(self.op)));
        }
        // _updateTitle
        let v = match self.var {
            Some(var) => e.var_value(var).clone(),
            None => Value::Num(0.0),
        };
        self.set_out(e, v);
    }
    /// _setValueOut: set for numbers/strings, setRef for arrays (the same thing here)
    fn set_out(&mut self, e: &mut Engine, v: Value) {
        e.set(self.out, v);
    }
}

impl Op for VarGet {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.name {
            self.init_var(e); // _changeVar
        }
    }
    fn variables_changed(&mut self, e: &mut Engine) {
        self.init_var(e);
    }
    fn init(&mut self, e: &mut Engine) {
        self.init_var(e);
    }
    fn var_changed(&mut self, e: &mut Engine, _listener: u64, v: &Value) {
        self.set_out(e, v.clone());
    }
}
