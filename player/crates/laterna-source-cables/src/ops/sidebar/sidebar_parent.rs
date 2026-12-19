//! Sidebar element references

use std::rc::Rc;
use crate::engine::{Engine, PortId, Value};

/// The `{ parentElement, parentOp }` objects sidebar ops pass down their "childs" ports.
struct SidebarParent;

pub(super) fn sidebar_ref() -> Value {
    Value::Obj(Rc::new(SidebarParent))
}

/// `parent && parent.parentElement`
pub(super) fn is_sidebar_parent(v: &Value) -> bool {
    match v {
        Value::Obj(o) => o.is::<SidebarParent>(),
        _ => false,
    }
}

/// The onParentChanged of the sidebar items: siblings.set(null), then siblings.set(parent) when
/// the parent carries a sidebar element.
pub(super) fn pass_sidebar_parent(e: &mut Engine, link: PortId, siblings: PortId) {
    e.set(siblings, Value::None);
    let parent = e.get(link).clone();
    if is_sidebar_parent(&parent) {
        e.set(siblings, parent);
    }
}
