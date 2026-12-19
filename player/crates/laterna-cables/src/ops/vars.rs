//! Ops.Vars.*: patch variables. The variable ops follow corelibs/vargetset (VarSetOpWrapper / VarGetOpWrapper); the
//! variables themselves live in the engine (`Engine::set_var_value`, `var_on`, "variablesChanged").

use crate::engine::{Builder, Dir, Engine, Kind, Op, OpId, PortId, Value, var_key, VarListener};
use crate::ops::Registry;
use crate::ops::js::parse_float;

/// op.inDropDown("Variable", [], "", true): a hidden string port; without the index port its
/// value stays the Port default 0.0 until the patch sets a name.
fn var_name_port(b: &mut Builder) -> PortId {
    let p = b.in_string("Variable", "");
    b.e.ports[p].value = Value::Num(0.0);
    b.hide(p);
    p
}

/// op.outString(name): starts as ""
pub(crate) fn out_string(b: &mut Builder, name: &str) -> PortId {
    b.e.add_port(b.op, name, Dir::Out, Kind::String, Value::Str("".into()))
}

/// JavaScript `v != 0` (loose) for the names the variable ops test.
fn loose_ne_zero(v: &Value) -> bool {
    match v {
        Value::None => true, // null != 0
        _ => v.num() != 0.0,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum VarType {
    Number,
    String,
    Array,
    // --- vars2 ---
    Object,
    Texture,
}

// Ops.Vars.VarSetNumber_v2 / VarSetString_v2 (VarSetOpWrapper without trigger port) -------------

struct VarSet {
    ty: VarType,
    val: PortId,
    name: PortId,
    /// this._var: cached until the name changes (or any variable is created)
    var: Option<usize>,
}

fn var_set(b: &mut Builder, ty: VarType) -> Box<dyn Op> {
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

pub fn var_set_number_v2(b: &mut Builder) -> Box<dyn Op> {
    var_set(b, VarType::Number)
}

pub fn var_set_string_v2(b: &mut Builder) -> Box<dyn Op> {
    var_set(b, VarType::String)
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

// Ops.Vars.VarGetNumber_v2 / VarGetString / VarGetArray_v2 (VarGetOpWrapper) -------------------

struct VarGet {
    op: OpId,
    out: PortId,
    name: PortId,
    var: Option<usize>,
    listener: Option<u64>,
}

fn var_get(b: &mut Builder, ty: VarType) -> Box<dyn Op> {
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

pub fn var_get_number_v2(b: &mut Builder) -> Box<dyn Op> {
    var_get(b, VarType::Number)
}

pub fn var_get_string(b: &mut Builder) -> Box<dyn Op> {
    var_get(b, VarType::String)
}

pub fn var_get_array_v2(b: &mut Builder) -> Box<dyn Op> {
    var_get(b, VarType::Array)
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

// Ops.Vars.VarSetArray (v1) ----------------------------------------------------------------------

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

// Ops.Vars.VarGetArray (v1) ----------------------------------------------------------------------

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

// Object variables (VarSetObject_v2 / VarGetObject_v2), VarSetArray_v2, texture variables, and the
// JSON object ops. A JSON object travels as `Value::Obj(Rc<serde_json::Value>)`.

pub fn var_set_object_v2(b: &mut Builder) -> Box<dyn Op> {
    var_set(b, VarType::Object)
}

pub fn var_get_object_v2(b: &mut Builder) -> Box<dyn Op> {
    var_get(b, VarType::Object)
}

pub fn var_set_array_v2(b: &mut Builder) -> Box<dyn Op> {
    var_set(b, VarType::Array)
}

pub fn var_set_texture_v2(b: &mut Builder) -> Box<dyn Op> {
    var_set(b, VarType::Texture)
}

pub fn var_get_texture_v2(b: &mut Builder) -> Box<dyn Op> {
    var_get(b, VarType::Texture)
}

// Ops.Vars.VarTriggerNumber (VarSetOpWrapper with trigger and next ports) -----------------------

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

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Vars.VarGetArray_v2", var_get_array_v2);
    r.insert("Ops.Vars.VarGetArray", var_get_array);
    r.insert("Ops.Vars.VarGetNumber_v2", var_get_number_v2);
    r.insert("Ops.Vars.VarGetObject_v2", var_get_object_v2);
    r.insert("Ops.Vars.VarGetString", var_get_string);
    r.insert("Ops.Vars.VarGetTexture_v2", var_get_texture_v2);
    r.insert("Ops.Vars.VarSetArray_v2", var_set_array_v2);
    r.insert("Ops.Vars.VarSetArray", var_set_array);
    r.insert("Ops.Vars.VarSetNumber_v2", var_set_number_v2);
    r.insert("Ops.Vars.VarSetObject_v2", var_set_object_v2);
    r.insert("Ops.Vars.VarSetString_v2", var_set_string_v2);
    r.insert("Ops.Vars.VarSetTexture_v2", var_set_texture_v2);
    r.insert("Ops.Vars.VarTriggerNumber", var_trigger_number);
}
