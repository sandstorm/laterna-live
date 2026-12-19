//! Ops.Gl.GLTF.GltfGeometry

use crate::engine::{Builder, Engine, Op, PortId, Value};
use super::current_scene::current_scene;

/// The geometry of a mesh of the current scene, by mesh name ("exact", "starts with", "contains") and
/// submesh (primitive) index; looked up again when the scene reloads.
struct GltfGeometry {
    name: PortId,
    match_mode: PortId,
    submesh: PortId,
    next: PortId,
    geom_out: PortId,
    found: PortId,
    /// the mesh was found (mesh != null in the JavaScript)
    has_mesh: bool,
    loaded: Option<u64>,
}

pub fn gltf_geometry(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Update");
    let name = b.in_string("Name", "default");
    let match_mode = b.in_string("Name Match", "exact");
    let submesh = b.in_float("Submesh", 0.0);
    Box::new(GltfGeometry {
        name,
        match_mode,
        submesh,
        next: b.out_trigger("Next"),
        geom_out: b.out_object("Geometry"),
        found: b.out_number("Found"),
        has_mesh: false,
        loaded: None,
    })
}

impl Op for GltfGeometry {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.name || p == self.match_mode || p == self.submesh {
            e.set(self.geom_out, Value::None);
            self.has_mesh = false;
            e.set_num(self.found, 0.0);
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let Some(scene) = current_scene() else { return };
        let loaded = scene.borrow().loaded;
        if self.loaded != Some(loaded) {
            self.has_mesh = false;
        }
        if !self.has_mesh {
            self.loaded = Some(loaded);
            let name = e.get(self.name).as_str();
            let mode = e.get(self.match_mode).as_str();
            // inInt: the saved value as an integer, Math.abs for the index
            let idx = (e.num(self.submesh) as i64).unsigned_abs() as usize;
            let g = scene.borrow();
            let mut geom = None;
            for m in &g.meshes {
                let matches = match &*mode {
                    "exact" => m.name == *name,
                    "contains" => m.name.contains(&*name),
                    _ => m.name.starts_with(&*name),
                };
                if matches {
                    // mesh = meshes[i]: set even when the submesh is missing
                    self.has_mesh = true;
                    if let Some(p) = m.prims.get(idx) {
                        geom = Some(p.geom.clone());
                        break;
                    }
                }
            }
            drop(g);
            let found = geom.is_some();
            e.set(self.geom_out, geom.map(|g| Value::Obj(g)).unwrap_or(Value::None));
            e.set_num(self.found, if found { 1.0 } else { 0.0 });
        }
        e.trigger(self.next);
    }
}
