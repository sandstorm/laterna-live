//! Loading a patch.json: ops from the registry, port values, links (`Engine::load`).

use std::collections::HashMap;
use serde_json::Value as Json;
use super::builder::Builder;
use super::graph::Engine;
use super::op::{Constructor, OpSlot};
use super::port::{Dir, Kind, Port};
use super::timeline::{AnimatedPort, TIMER_START_EPS};
use super::value::{OpId, PortId, Value};

pub struct LoadReport {
    pub unsupported: Vec<String>,
    pub warnings: Vec<String>,
}

impl Engine {
    /// Patch.deSerialize: create ops in file order and set their in-port values, then links.
    pub fn load(&mut self, patch: &Json, registry: &HashMap<&'static str, Constructor>) -> LoadReport {
        let mut report = LoadReport { unsupported: vec![], warnings: vec![] };
        let mut by_id: HashMap<String, OpId> = HashMap::new();
        let mut port_vars: Vec<(PortId, String)> = vec![];
        let ops = patch.get("ops").and_then(|o| o.as_array()).map(|v| v.as_slice()).unwrap_or(&[]);

        // new Patch(): this.timer.play()
        self.timer.play_at(self.now + TIMER_START_EPS);
        self.free_start = self.now + TIMER_START_EPS;

        for o in ops {
            laterna_base_gl::let_others();
            let name = o.get("objName").and_then(|v| v.as_str()).unwrap_or("?").to_string();
            let id = o.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let op = self.ops.len();
            self.ops.push(OpSlot { name: name.clone(), id: id.clone(), ports: vec![], imp: None, supported: false, title: o.pointer("/uiAttribs/title").and_then(|t| t.as_str()).unwrap_or("").to_string() });
            by_id.insert(id, op);
            if let Some(ctor) = registry.get(name.as_str()) {
                let imp = ctor(&mut Builder { e: self, op, json: Some(o) });
                self.ops[op].imp = Some(imp);
                self.ops[op].supported = true;
            } else if !report.unsupported.contains(&name) {
                report.unsupported.push(name.clone());
            }
            for pin in o.get("portsIn").and_then(|p| p.as_array()).map(|v| v.as_slice()).unwrap_or(&[]) {
                let (Some(pname), Some(v)) = (pin.get("name").and_then(|n| n.as_str()), pin.get("value")) else { continue };
                if let Some(p) = self.find_port(op, pname) {
                    if self.ports[p].kind != Kind::Object && self.ports[p].kind != Kind::Texture {
                        self.set(p, Value::from_json(v));
                    }
                }
            }
            // port.deSerializeSettings: keyframe animation, useVariable
            for pin in o.get("portsIn").and_then(|p| p.as_array()).map(|v| v.as_slice()).unwrap_or(&[]) {
                let Some(pname) = pin.get("name").and_then(|n| n.as_str()) else { continue };
                if let (Some(var), Some(p)) = (pin.get("useVariable").and_then(|v| v.as_str()).filter(|v| !v.is_empty()), self.find_port(op, pname)) {
                    port_vars.push((p, var.to_string()));
                }
                let animated = pin.get("animated").map(|a| a.as_bool().unwrap_or(false) || a.as_f64().unwrap_or(0.0) != 0.0).unwrap_or(false);
                let anim_json = pin.get("anim").filter(|a| a.is_object());
                if !animated && anim_json.is_none() {
                    continue;
                }
                let Some(p) = self.find_port(op, pname) else { continue };
                // --- timeline --- animated by its op's constructor (Builder::animated): the file's
                // keys replace the constructor's
                if let Some(i) = self.animated.iter().position(|a| a.port == p) {
                    if let Some(j) = anim_json {
                        let anim = laterna_algo_keyframes::Anim::from_json(j);
                        // Anim.deserialize: "if (obj.loop) this.loop = obj.loop"
                        self.animated[i].anim = match anim.looping() {
                            laterna_algo_keyframes::Loop::Off => anim.with_looping(self.animated[i].anim.looping()),
                            _ => anim,
                        };
                    }
                    continue;
                }
                let mut anim = anim_json.map(laterna_algo_keyframes::Anim::from_json).unwrap_or_default();
                if anim.keys().is_empty() {
                    // setAnimated(true) on a port without keys keys its current value at t=0
                    anim = laterna_algo_keyframes::Anim::constant(self.ports[p].value.num()).with_looping(anim.looping());
                }
                if animated {
                    self.animated.push(AnimatedPort::new(p, anim));
                    self.timeline.anim_index = None; // --- timeline ---
                } else {
                    // --- timeline --- port.anim without animation still counts for animMaxTime
                    self.timeline.inactive_anim_max = self.timeline.inactive_anim_max.max(anim.length());
                }
            }
        }

        // Patch.EVENT_VALUESSET / op.onLoadedValueSet, for all ops before the links are created. Ports
        // an op creates there (e.g. CustomShader's uniforms) get their saved values afterwards
        // (initDataOnLoad does that in the op).
        let base = self.ops.len() - ops.len();
        for (i, o) in ops.iter().enumerate() {
            let op = base + i;
            let before = self.ops[op].ports.len();
            self.with_op(op, |o, e| o.values_set(e));
            if self.ops[op].ports.len() == before {
                continue;
            }
            let new: Vec<PortId> = self.ops[op].ports[before..].to_vec();
            for pin in o.get("portsIn").and_then(|p| p.as_array()).map(|v| v.as_slice()).unwrap_or(&[]) {
                let (Some(pname), Some(v)) = (pin.get("name").and_then(|n| n.as_str()), pin.get("value")) else { continue };
                if let Some(&p) = new.iter().find(|&&p| self.ports[p].name.as_str() == pname) {
                    if self.ports[p].kind != Kind::Object && self.ports[p].kind != Kind::Texture {
                        self.set(p, Value::from_json(v));
                    }
                }
            }
        }

        let mut links = vec![];
        for o in ops {
            for side in ["portsIn", "portsOut"] {
                for port in o.get(side).and_then(|p| p.as_array()).map(|v| v.as_slice()).unwrap_or(&[]) {
                    for l in port.get("links").and_then(|l| l.as_array()).map(|v| v.as_slice()).unwrap_or(&[]) {
                        let s = |k: &str| l.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
                        links.push((s("objOut"), s("portOut"), s("objIn"), s("portIn")));
                    }
                }
            }
        }
        links.dedup();
        for (obj_out, port_out, obj_in, port_in) in links {
            let (Some(&a), Some(&b)) = (by_id.get(&obj_out), by_id.get(&obj_in)) else { continue };
            let pa = self.find_port(a, &port_out).or_else(|| self.placeholder_port(a, &port_out, Dir::Out));
            let pb = self.find_port(b, &port_in).or_else(|| self.placeholder_port(b, &port_in, Dir::In));
            let (Some(pa), Some(pb)) = (pa, pb) else {
                report.warnings.push(format!("link {}.{} -> {}.{}: port not found", self.ops[a].name, port_out, self.ops[b].name, port_in));
                continue;
            };
            if self.ports[pa].links.contains(&pb) {
                continue;
            }
            if self.ports[pa].hidden || self.ports[pb].hidden {
                report.warnings.push(format!("link {}.{} -> {}.{}: hidden port, not linked (as in cables)", self.ops[a].name, port_out, self.ops[b].name, port_in));
                continue;
            }
            self.ports[pa].links.push(pb);
            self.ports[pb].links.push(pa);
            // Link.link: p1 (the in-port) then p2 (the out-port) run onLinkChanged
            for p in [pb, pa] {
                let op = self.ports[p].op;
                self.with_op(op, |o, e| o.link_changed(e, p));
            }
            // new Link(): the in-port takes the current out value
            if self.ports[pa].kind != Kind::Trigger {
                let v = self.ports[pa].value.clone();
                self.set(pb, v);
            }
        }
        // Patch.deSerialize order: op.onLoaded() for all ops, then op.init(), then op.initVarPorts()
        // (each op's ports in creation order)
        for op in 0..self.ops.len() {
            laterna_base_gl::let_others();
            self.with_op(op, |o, e| o.patch_loaded(e));
        }
        for op in 0..self.ops.len() {
            self.with_op(op, |o, e| o.init(e));
        }
        port_vars.sort_by_key(|&(p, _)| (self.ports[p].op, self.ops[self.ports[p].op].ports.iter().position(|&q| q == p)));
        for (p, name) in port_vars {
            self.bind_port_variable(p, &name);
        }
        report
    }

    /// Unsupported ops get ports on demand so the rest of the graph still links up.
    fn placeholder_port(&mut self, op: OpId, name: &str, dir: Dir) -> Option<PortId> {
        if self.ops[op].supported {
            return None;
        }
        let id = self.ports.len();
        self.ports.push(Port { op, name: name.into(), dir, kind: Kind::Value, value: Value::None, links: vec![], hidden: false, change_always: false });
        self.ops[op].ports.push(id);
        Some(id)
    }
}
