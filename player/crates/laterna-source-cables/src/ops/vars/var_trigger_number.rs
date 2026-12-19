//! Ops.Vars.VarTriggerNumber (VarSetOpWrapper with trigger and next ports)

use crate::engine::{Builder, Engine, Op, PortId, Value, var_key};
use crate::ops::js::parse_float;
use super::var_type::{loose_ne_zero, var_name_port};

struct VarTriggerNumber {
    trigger: PortId,
    val: PortId,
    next: PortId,
    name: PortId,
    var: Option<usize>,
}

pub fn var_trigger_number(b: &mut Builder) -> Box<dyn Op> {
    let trigger = b.in_trigger("Trigger");
    let val = b.in_float("Value", 0.0);
    let next = b.out_trigger("Next");
    let name = var_name_port(b);
    let create = b.in_trigger("Create new variable");
    b.hide(create);
    let helper = b.in_trigger("");
    b.hide(helper);
    b.on_variables_changed();
    b.change_always(val);
    Box::new(VarTriggerNumber { trigger, val, next, name, var: None })
}

impl VarTriggerNumber {
    /// _updateName: with a trigger port, a missing variable is created as 0
    fn update_name(&mut self, e: &mut Engine) {
        self.var = None;
        let name = e.get(self.name).clone();
        if e.get_var(&var_key(&name)).is_none() && loose_ne_zero(&name) {
            e.set_var_value(&var_key(&name), Value::Num(0.0));
        }
    }
    /// _setVarValue(true), then next
    fn set_var_value(&mut self, e: &mut Engine) {
        let mut v = e.get(self.val).clone();
        let var = match self.var {
            Some(var) => var,
            None => {
                let name = e.get(self.name).clone();
                if !name.truthy() {
                    return;
                }
                if let Value::Str(s) = &v {
                    v = Value::Num(parse_float(s));
                }
                let var = e.set_var_value(&var_key(&name), v.clone());
                self.var = Some(var);
                var
            }
        };
        e.var_set(var, v);
        e.trigger(self.next);
    }
}

impl Op for VarTriggerNumber {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.name {
            self.update_name(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.trigger {
            self.set_var_value(e);
        }
    }
    fn variables_changed(&mut self, e: &mut Engine) {
        self.update_name(e);
    }
    fn init(&mut self, e: &mut Engine) {
        self.update_name(e);
    }
}
