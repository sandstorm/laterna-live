//! Ops.Gl.RenderGeometry

use crate::cgl::{Mesh, attribute_slot};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::gl::geometry::{drop_mesh, geometry, new_mesh};

struct RenderGeometry {
    geometry: PortId,
    vert_nums: PortId,
    trigger: PortId,
    mesh: Option<Mesh>,
}

pub fn render_geometry(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let geometry = b.in_object("Geometry");
    b.in_bool("Update All", true);
    b.in_bool("Update Face Indices", false);
    b.in_bool("Update Vertices", false);
    b.in_bool("Update Texcoords", false);
    Box::new(RenderGeometry { geometry, vert_nums: b.in_bool("Vertex Numbers", true), trigger: b.out_trigger("trigger"), mesh: None })
}

impl Op for RenderGeometry {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p != self.geometry && p != self.vert_nums {
            return;
        }
        // a new mesh from the geometry; every "Update" option re-uploads the same data
        drop_mesh(e, &mut self.mesh);
        if let Some(g) = geometry(e, self.geometry) {
            let mut mesh = new_mesh(e, &g);
            if !e.bool(self.vert_nums) {
                mesh.set_vertex_attribute(&e.cgl.gl, attribute_slot("attrVertIndex").unwrap(), &[], 1);
            }
            self.mesh = Some(mesh);
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if let Some(mesh) = &self.mesh {
            e.cgl.draw(mesh);
        }
        e.trigger(self.trigger);
    }
}

// Ops.Gl.RenderGeometry_v2
struct RenderGeometryV2 {
    geometry: PortId,
    active: PortId,
    vert_nums: PortId,
    trigger: PortId,
    mesh: Option<Mesh>,
    needs_update: bool,
}

pub fn render_geometry_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let geometry = b.in_object("Geometry");
    let active = b.in_bool("Render Mesh", true);
    let vert_nums = b.in_bool("Add Vertex Numbers", true);
    Box::new(RenderGeometryV2 { geometry, active, vert_nums, trigger: b.out_trigger("trigger"), mesh: None, needs_update: true })
}

impl Op for RenderGeometryV2 {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if p == self.geometry || p == self.vert_nums {
            self.needs_update = true;
        }
    }
    fn link_changed(&mut self, _e: &mut Engine, p: PortId) {
        if p == self.geometry {
            self.needs_update = true;
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.needs_update {
            self.needs_update = false;
            drop_mesh(e, &mut self.mesh);
            if let Some(g) = geometry(e, self.geometry) {
                let mut mesh = new_mesh(e, &g);
                if !e.bool(self.vert_nums) {
                    mesh.set_vertex_attribute(&e.cgl.gl, attribute_slot("attrVertIndex").unwrap(), &[], 1);
                }
                self.mesh = Some(mesh);
            }
        }
        if let (Some(mesh), true) = (&self.mesh, e.bool(self.active)) {
            e.cgl.draw(mesh);
        }
        e.trigger(self.trigger);
    }
}
