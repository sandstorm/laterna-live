//! Ops.Gl.GLTF.GltfNode_v2

use std::rc::Rc;
use crate::engine::{Builder, Engine, Op, PortId, Value};
use super::current_scene::{Scene, current_scene};

struct GltfNodeV2 {
    name: PortId,
    trans: PortId,
    draw: PortId,
    childs: PortId,
    ignore_material: PortId,
    next: PortId,
    geom_out: PortId,
    found: PortId,
    node: Option<usize>,
    searched: bool,
    /// (scene, its load id) the node was looked up in
    scene: Option<(Scene, u64)>,
}

pub fn gltf_node_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let name = b.in_string("Node Name", "");
    let trans = b.in_bool("Transformation", true);
    let draw = b.in_bool("Draw Mesh", true);
    let childs = b.in_bool("Draw Childs", true);
    let ignore_material = b.in_bool("Ignore Material", true);
    b.in_bool("Use Scene Time", true);
    b.in_float("Time", 0.0);
    Box::new(GltfNodeV2 {
        name, trans, draw, childs, ignore_material,
        next: b.out_trigger("Next"),
        geom_out: b.out_object("Geometry"),
        found: b.out_number("Found"),
        node: None,
        searched: false,
        scene: None,
    })
}

impl Op for GltfNodeV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.name {
            e.set(self.geom_out, Value::None);
            self.node = None;
            self.searched = false;
            e.set_num(self.found, 0.0);
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let Some(scene) = current_scene() else {
            e.set_num(self.found, 0.0);
            return;
        };
        let loaded = scene.borrow().loaded;
        if !matches!(&self.scene, Some((s, l)) if Rc::ptr_eq(s, &scene) && *l == loaded) {
            self.scene = Some((scene.clone(), loaded));
            self.node = None;
            self.searched = false;
        }
        if self.node.is_none() && !self.searched {
            self.searched = true;
            let name = e.get(self.name).as_str();
            let g = scene.borrow();
            // nodesByName: a Map filled in node order, the last node of a name wins
            self.node = g.find_nodes(&name).last().copied();
            let geom = self.node.and_then(|i| g.nodes[i].mesh).and_then(|m| g.meshes[m].prims.first()).map(|p| p.geom.clone());
            drop(g);
            if let Some(n) = self.node {
                if scene.borrow().nodes[n].mesh.is_some() {
                    e.set(self.geom_out, geom.map(|g| Value::Obj(g)).unwrap_or(Value::None));
                }
            }
            e.set_num(self.found, if self.node.is_some() { 1.0 } else { 0.0 });
        }
        e.cgl.push_model_matrix();
        let trans = e.bool(self.trans);
        if let Some(n) = self.node {
            let mut g = scene.borrow_mut();
            if trans {
                e.cgl.push_model_matrix();
                g.transform(&mut e.cgl, n);
            }
            let (draw, childs, ign) = (e.bool(self.draw), e.bool(self.childs), e.bool(self.ignore_material));
            g.render_node(&mut e.cgl, n, !trans, !draw, ign, !childs, true);
        }
        e.trigger(self.next);
        if self.node.is_some() && trans {
            e.cgl.pop_model_matrix();
        }
        e.cgl.pop_model_matrix();
    }
}
