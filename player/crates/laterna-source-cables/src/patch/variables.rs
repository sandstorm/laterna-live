//! Patch variables as controls.

use laterna_source::{Param, ParamKind, ParamValue};
use crate::engine::{Engine, Value};
use super::SWITCHER_VARS;
use super::marks::parse_marks;

/// The patch's variables. The title of the op setting one (renamed in the editor) can carry marks, as a shader
/// uniform's comment does: "speed  range 0 4" gives a slider, "hidden" no control.
pub(super) fn variables(e: &Engine) -> Vec<Param> {
    let mut marks = std::collections::HashMap::new();
    for o in e.ops.iter().filter(|o| o.name.starts_with("Ops.Vars.VarSet") && !o.title.is_empty()) {
        if let Some(p) = o.ports.iter().copied().find(|&p| e.ports[p].name == "Variable") {
            marks.insert(e.ports[p].value.as_str().to_string(), parse_marks(&o.title));
        }
    }
    let mut out = vec![];
    for (name, v) in e.var_list() {
        let m = marks.get(&name).cloned().unwrap_or_default();
        if name.starts_with('_') || SWITCHER_VARS.contains(&name.as_str()) || m.hidden {
            continue;
        }
        let (kind, default) = match v {
            Value::Num(n) => (ParamKind::Float { min: m.range.map(|r| r.0), max: m.range.map(|r| r.1) }, ParamValue::Float(n)),
            Value::Bool(b) => (ParamKind::Bool, ParamValue::Bool(b)),
            Value::Str(s) => (ParamKind::Text, ParamValue::Text(s.to_string())),
            _ => continue,
        };
        out.push(Param { label: name.clone(), name, kind, default });
    }
    out
}
