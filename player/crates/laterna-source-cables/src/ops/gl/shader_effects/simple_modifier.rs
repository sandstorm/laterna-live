//! Simple CGL.ShaderModifier ops: fixed modules, uniforms bound to ports, defines toggled by bool ports

use crate::cgl::{Stage, UniformValue};
use crate::engine::{Engine, Op, PortId};
use crate::shadermod::{ModuleDef, ShaderModifier};

/// A modifier op that only binds its modifier around its children (mod.bind(); next.trigger(); mod.unbind()).
pub(super) struct SimpleModifier {
    next: PortId,
    /// (unprefixed uniform name, ports): F1..F4 from the port values
    uniforms: Vec<(&'static str, Vec<PortId>)>,
    /// (define, bool port)
    defines: Vec<(&'static str, PortId)>,
    modifier: ShaderModifier,
}

fn ports_value(e: &Engine, ports: &[PortId]) -> UniformValue {
    let v: Vec<f32> = ports.iter().map(|p| e.num(*p) as f32).collect();
    match v.len() {
        1 => UniformValue::F1(v[0]),
        2 => UniformValue::F2([v[0], v[1]]),
        3 => UniformValue::F3([v[0], v[1], v[2]]),
        _ => UniformValue::F4([v[0], v[1], v[2], v[3]]),
    }
}

impl SimpleModifier {
    pub(super) fn new(e: &Engine, next: PortId, mods: Vec<ModuleDef>, uniforms: Vec<(&'static str, Stage, Vec<PortId>)>, defines: Vec<(&'static str, PortId)>) -> SimpleModifier {
        let mut m = ShaderModifier::new();
        for d in mods {
            m.add_module(d);
        }
        for (name, stage, ports) in &uniforms {
            m.add_uniform(*stage, name, ports_value(e, ports));
        }
        for (d, p) in &defines {
            m.toggle_define(d, e.bool(*p));
        }
        SimpleModifier { next, uniforms: uniforms.into_iter().map(|(n, _, p)| (n, p)).collect(), defines, modifier: m }
    }
}

impl Op for SimpleModifier {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        for (d, port) in &self.defines {
            if *port == p {
                self.modifier.toggle_define(d, e.bool(p));
            }
        }
        for (name, ports) in &self.uniforms {
            if ports.contains(&p) {
                let v = ports_value(e, ports);
                self.modifier.set_uniform(&mut e.cgl, name, v);
            }
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        self.modifier.bind(&mut e.cgl);
        e.trigger(self.next);
        self.modifier.unbind(&mut e.cgl);
    }
}
