//! A port: its kind, direction, value and links.

use super::value::{OpId, PortId, Value};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Value,
    Trigger,
    Object,
    Array,
    String,
    Texture,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dir {
    In,
    Out,
}

pub struct Port {
    pub op: OpId,
    pub name: String,
    pub dir: Dir,
    pub kind: Kind,
    pub value: Value,
    pub links: Vec<PortId>,
    /// uiAttribs.hidePort: Link.canLink refuses hidden ports, so links to them are dropped
    pub hidden: bool,
    /// port.changeAlways: set() runs onChange even when the value did not change
    pub change_always: bool,
}
