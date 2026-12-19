//! `Builder`: creates an op's ports while its constructor runs, in the JavaScript op's order.

use serde_json::Value as Json;
use super::graph::Engine;
use super::port::{Dir, Kind};
use super::value::{OpId, PortId, Value};

pub struct Builder<'a> {
    pub e: &'a mut Engine,
    pub op: OpId,
    /// the op's entry in the patch file (multi-port counts and other serialized port attributes)
    pub json: Option<&'a Json>,
}

impl<'a> Builder<'a> {
    /// op.inMultiPort2 / outMultiPort2: sub-ports "<name>_0", "<name>_1", ... (the last one is the
    /// "add port"), as many as the file's multiPortNum (at least `min`). Returns all sub-ports; the
    /// multi-port's value (port.get()) is all but the last. Numbers start at 0, strings at "".
    pub fn multi_port2(&mut self, name: &str, dir: Dir, kind: Kind, min: usize) -> Vec<PortId> {
        let side = if dir == Dir::In { "portsIn" } else { "portsOut" };
        let n = self
            .json
            .and_then(|j| j.get(side))
            .and_then(|p| p.as_array())
            .and_then(|ports| ports.iter().find(|p| p.get("name").and_then(|n| n.as_str()) == Some(name)))
            .and_then(|p| p.get("multiPortNum").or_else(|| p.get("uiAttribs").and_then(|u| u.get("multiPortNum"))))
            .and_then(|v| v.as_f64())
            .map(|v| v as usize)
            .unwrap_or(0)
            .max(min);
        // the multi-port itself (an array port, never linked)
        self.port(name, dir, Kind::Array, Value::None);
        let prefix = if name.ends_with(' ') { name.to_string() } else { format!("{name}_") };
        (0..n)
            .map(|i| {
                let v = match kind {
                    Kind::Value => Value::Num(0.0),
                    Kind::String => Value::Str("".into()),
                    _ => Value::None,
                };
                self.port(&format!("{prefix}{i}"), dir, kind, v)
            })
            .collect()
    }

    fn port(&mut self, name: &str, dir: Dir, kind: Kind, value: Value) -> PortId {
        self.e.add_port(self.op, name, dir, kind, value)
    }

    pub fn in_float(&mut self, name: &str, v: f64) -> PortId {
        self.port(name, Dir::In, Kind::Value, Value::Num(v))
    }

    pub fn in_bool(&mut self, name: &str, v: bool) -> PortId {
        self.port(name, Dir::In, Kind::Value, Value::Bool(v))
    }

    pub fn in_string(&mut self, name: &str, v: &str) -> PortId {
        self.port(name, Dir::In, Kind::String, Value::Str(v.into()))
    }

    pub fn in_trigger(&mut self, name: &str) -> PortId {
        self.port(name, Dir::In, Kind::Trigger, Value::None)
    }

    pub fn in_object(&mut self, name: &str) -> PortId {
        self.port(name, Dir::In, Kind::Object, Value::None)
    }

    pub fn out_trigger(&mut self, name: &str) -> PortId {
        self.port(name, Dir::Out, Kind::Trigger, Value::None)
    }

    pub fn out_number(&mut self, name: &str) -> PortId {
        self.port(name, Dir::Out, Kind::Value, Value::Num(0.0))
    }

    pub fn out_object(&mut self, name: &str) -> PortId {
        self.port(name, Dir::Out, Kind::Object, Value::None)
    }

    pub fn in_texture(&mut self, name: &str) -> PortId {
        self.port(name, Dir::In, Kind::Texture, Value::None)
    }

    pub fn out_texture(&mut self, name: &str) -> PortId {
        self.port(name, Dir::Out, Kind::Texture, Value::None)
    }

    /// port.setUiAttribs({ hidePort: true })
    pub fn hide(&mut self, p: PortId) {
        self.e.ports[p].hidden = true;
    }

    pub fn out_array(&mut self, name: &str) -> PortId {
        self.port(name, Dir::Out, Kind::Array, Value::None)
    }

    pub fn in_array(&mut self, name: &str) -> PortId {
        self.port(name, Dir::In, Kind::Array, Value::None)
    }

    /// op.outString(name): starts as ""
    pub fn out_string(&mut self, name: &str) -> PortId {
        self.port(name, Dir::Out, Kind::String, Value::Str("".into()))
    }

    /// Run `anim_frame` every frame (op.patch.addOnAnimFrame).
    pub fn anim_frame(&mut self) {
        if !self.e.anim_ops.contains(&self.op) {
            self.e.anim_ops.push(self.op);
        }
    }

    pub fn random(&mut self) -> f64 {
        self.e.random.next()
    }

    /// port.changeAlways = true
    pub fn change_always(&mut self, p: PortId) {
        self.e.ports[p].change_always = true;
    }

    /// op.patch.addEventListener("variablesChanged", ...): calls `Op::variables_changed`
    pub fn on_variables_changed(&mut self) {
        self.e.vars.changed_listeners.push(self.op);
    }

    /// Run `before_frame` before every frame (setTimeout, addNextFrameOnceCallback).
    pub fn before_frame(&mut self) {
        if !self.e.before_frame_ops.contains(&self.op) {
            self.e.before_frame_ops.push(self.op);
        }
    }
}
