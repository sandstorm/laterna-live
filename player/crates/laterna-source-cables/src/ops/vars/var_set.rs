//! Ops.Vars.VarSetNumber_v2 / VarSetString_v2 (VarSetOpWrapper without trigger port)

use crate::engine::{Builder, Engine, Op, PortId, Value, var_key};
use crate::ops::js::parse_float;
use super::var_type::{VarType, loose_ne_zero, var_name_port};

struct VarSet {
    ty: VarType,
    val: PortId,
    name: PortId,
    /// this._var: cached until the name changes (or any variable is created)
    var: Option<usize>,
}

pub(super) fn var_set(b: &mut Builder, ty: VarType) -> Box<dyn Op> {
    let val = match ty {
        VarType::String => b.in_string("Value", "New String"),
        VarType::Array => b.in_array("Value"),
        VarType::Object => b.in_object("Value"),
        VarType::Texture => b.in_texture("Value"),
        _ => b.in_float("Value", 0.0),
    };
    let name = var_name_port(b);
    let create = b.in_trigger("Create new variable");
    b.hide(create);
    let helper = b.in_trigger(""); // inUiTriggerButtons("", ["Rename"])
    b.hide(helper);
    b.on_variables_changed();
    b.change_always(val);
    Box::new(VarSet { ty, val, name, var: None })
}

impl VarSet {
    /// _updateName
    fn update_name(&mut self, e: &mut Engine) {
        self.var = None;
        let name = e.get(self.name).clone();
        if e.get_var(&var_key(&name)).is_none() && loose_ne_zero(&name) {
            self.set_var_value(e); // "kept because of compatibility anxiety"
        }
    }

    /// _setVarValue
    fn set_var_value(&mut self, e: &mut Engine) {
        let mut v = e.get(self.val).clone();
        let var = match self.var {
            Some(var) => var,
            None => {
                let name = e.get(self.name).clone();
                if !name.truthy() {
                    return;
                }
                if self.ty == VarType::Number {
                    if let Value::Str(s) = &v {
                        v = Value::Num(parse_float(s));
                    }
                }
                let var = e.set_var_value(&var_key(&name), v.clone());
                self.var = Some(var);
                var
            }
        };
        e.var_set(var, v);
    }
}

impl Op for VarSet {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.name {
            self.update_name(e);
        } else if p == self.val {
            self.set_var_value(e);
        }
    }
    fn variables_changed(&mut self, e: &mut Engine) {
        self.update_name(e);
    }
    fn init(&mut self, e: &mut Engine) {
        self.update_name(e);
        self.set_var_value(e);
    }
}
