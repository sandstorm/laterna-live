//! Named triggers (patch.namedTriggers) and patch.config functions (Ops.Cables.Function).

use super::graph::Engine;
use super::value::{OpId, Value};

impl Engine {
    /// patch.config[name] = fn
    pub fn set_function(&mut self, name: &str, op: OpId) {
        self.functions.insert(name.to_string(), op);
    }

    /// patch.config[name](args), if it exists
    pub fn call_function(&mut self, name: &str, args: &Value) -> bool {
        let Some(&op) = self.functions.get(name) else { return false };
        self.with_op(op, |o, e| o.called(e, args));
        true
    }

    /// patch.namedTriggers[name] = patch.namedTriggers[name] || []
    pub fn named_trigger_ensure(&mut self, name: &str) {
        self.named_triggers.entry(name.to_string()).or_default();
    }

    /// Remove `op`'s callback from patch.namedTriggers[name] (splice of indexOf).
    pub fn named_trigger_remove(&mut self, name: &str, op: OpId) {
        if let Some(list) = self.named_triggers.get_mut(name) {
            if let Some(i) = list.iter().position(|&o| o == op) {
                list.remove(i);
            }
        }
    }

    /// Push `op`'s callback onto patch.namedTriggers[name].
    pub fn named_trigger_add(&mut self, name: &str, op: OpId) {
        self.named_triggers.entry(name.to_string()).or_default().push(op);
    }

    /// Call every callback in patch.namedTriggers[name] (`Op::called`); false when the name is unknown.
    pub fn fire_named_trigger(&mut self, name: &str) -> bool {
        let Some(list) = self.named_triggers.get(name) else { return false };
        for op in list.clone() {
            self.with_op(op, |o, e| o.called(e, &Value::None));
        }
        true
    }
}
