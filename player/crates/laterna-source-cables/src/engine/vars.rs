//! Patch variables (core_variable.js PatchVariable, patch.setVarValue/getVar) and the "variablesChanged" event.

use std::collections::HashMap;
use super::graph::Engine;
use super::port::Kind;
use super::value::{OpId, PortId, Value};

/// Patch variables (core_variable.js PatchVariable, patch.setVarValue/getVar) and the
/// "variablesChanged" patch event.
#[derive(Default)]
pub struct Vars {
    list: Vec<PatchVar>,
    index: HashMap<String, usize>,
    /// ops listening to "variablesChanged", in registration order
    pub(super) changed_listeners: Vec<OpId>,
    next_listener: u64,
}

struct PatchVar {
    value: Value,
    /// "change" listeners in registration order: (listener id, target)
    listeners: Vec<(u64, VarListener)>,
}

#[derive(Clone, Copy)]
pub enum VarListener {
    /// calls `Op::var_changed` with the listener id
    Op(OpId),
    /// port.setVariable: the port is set to every new value
    Port(PortId),
}

/// The key JavaScript uses for `patch._variables[name]` (object keys are strings: 0 -> "0").
pub fn var_key(v: &Value) -> String {
    match v {
        Value::None => "null".into(),
        _ => v.as_str(),
    }
}

impl Engine {
    // -- patch variables and functions (core_patch.js setVarValue/getVar, core_variable.js) -----
    /// patch.getVar(name): the variable's index
    pub fn get_var(&self, name: &str) -> Option<usize> {
        self.vars.index.get(name).copied()
    }

    pub fn var_value(&self, var: usize) -> &Value {
        &self.vars.list[var].value
    }

    /// The patch variables, by name (sorted), with their values.
    pub fn var_list(&self) -> Vec<(String, Value)> {
        let mut v: Vec<(String, Value)> = self.vars.index.iter().map(|(n, i)| (n.clone(), self.vars.list[*i].value.clone())).collect();
        v.sort_by(|a, b| a.0.cmp(&b.0));
        v
    }

    /// patch.setVarValue(name, v): sets an existing variable, or creates it (its constructor's
    /// change event has no listeners yet) and emits "variablesChanged".
    pub fn set_var_value(&mut self, name: &str, v: Value) -> usize {
        if let Some(i) = self.get_var(name) {
            self.var_set(i, v);
            return i;
        }
        let i = self.vars.list.len();
        self.vars.list.push(PatchVar { value: v, listeners: vec![] });
        self.vars.index.insert(name.to_string(), i);
        // emitEvent walks the live listener list
        let mut k = 0;
        while k < self.vars.changed_listeners.len() {
            let op = self.vars.changed_listeners[k];
            self.with_op(op, |o, e| o.variables_changed(e));
            k += 1;
        }
        i
    }

    /// variable.setValue(v): stores and emits "change" to all listeners (no change check).
    pub fn var_set(&mut self, var: usize, v: Value) {
        self.vars.list[var].value = v.clone();
        // live list, as emitEvent: a listener removed during the walk shifts the rest
        let mut k = 0;
        while k < self.vars.list[var].listeners.len() {
            let (id, target) = self.vars.list[var].listeners[k];
            match target {
                VarListener::Op(op) => self.with_op(op, |o, e| o.var_changed(e, id, &v)),
                VarListener::Port(p) => {
                    if self.ports[p].kind == Kind::Object || self.ports[p].kind == Kind::Texture {
                        self.set(p, Value::None);
                    }
                    self.set(p, v.clone());
                }
            }
            k += 1;
        }
    }

    /// variable.on("change", ...): returns the listener id for `var_off`
    pub fn var_on(&mut self, var: usize, target: VarListener) -> u64 {
        self.vars.next_listener += 1;
        let id = self.vars.next_listener;
        self.vars.list[var].listeners.push((id, target));
        id
    }

    /// variable.off(listener); unknown ids are ignored (cables only warns)
    pub fn var_off(&mut self, id: u64) {
        for v in &mut self.vars.list {
            v.listeners.retain(|(l, _)| *l != id);
        }
    }

    /// port.setVariable(name), as op.initVarPorts runs it after loading
    pub(super) fn bind_port_variable(&mut self, p: PortId, name: &str) {
        self.animated.retain(|a| a.port != p); // setAnimated(false)
        self.timeline.anim_index = None; // --- timeline ---
        let Some(var) = self.get_var(name) else { return };
        self.var_on(var, VarListener::Port(p));
        let v = self.var_value(var).clone();
        self.set(p, v);
        self.force_change(p);
    }
}
