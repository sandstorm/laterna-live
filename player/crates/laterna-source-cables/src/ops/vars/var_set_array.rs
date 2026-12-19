//! Ops.Vars.VarSetArray (v1)

use crate::engine::{Builder, Engine, Op, PortId, Value, var_key};
use super::var_set::var_set;
use super::var_type::{VarType, var_name_port};

struct VarSetArray {
    name: PortId,
    val: PortId,
}

pub fn var_set_array(b: &mut Builder) -> Box<dyn Op> {
    let name = var_name_port(b);
    let create = b.in_trigger("Create new variable");
    b.hide(create);
    let val = b.in_array("Array");
    b.e.ports[val].value = Value::Num(0.0); // inArray without default keeps the Port default 0.0
    b.change_always(val);
    b.on_variables_changed();
    let op = VarSetArray { name, val };
    // updateVarNamesDropdown() -> updateName() -> update(): runs with the default name 0, so the
    // first VarSetArray creates the variable "0" (the dropdowns filter it out)
    op.update(b.e);
    Box::new(op)
}

impl VarSetArray {
    fn update(&self, e: &mut Engine) {
        let name = var_key(e.get(self.name));
        let v = e.get(self.val).clone();
        e.set_var_value(&name, v);
    }
}

impl Op for VarSetArray {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.name || p == self.val {
            self.update(e);
        }
    }
    fn variables_changed(&mut self, e: &mut Engine) {
        self.update(e);
    }
}

pub fn var_set_array_v2(b: &mut Builder) -> Box<dyn Op> {
    var_set(b, VarType::Array)
}
