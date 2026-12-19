//! Ops.Gl.GLTF.GltfSetMaterial

use crate::engine::{Builder, Engine, Op, PortId};

/// A shader for a glTF material name; the scene reads both ports through the link ("Materials")
struct GltfSetMaterial {
    shader: PortId,
    name: PortId,
    out: PortId,
}

pub fn gltf_set_material(b: &mut Builder) -> Box<dyn Op> {
    let shader = b.in_object("Shader");
    let name = b.in_string("Material Name", "none");
    let out = b.out_object("Material");
    Box::new(GltfSetMaterial { shader, name, out })
}

impl Op for GltfSetMaterial {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.shader || p == self.name {
            // outMat.setRef(inShader.get() || cgl.getDefaultShader())
            let s = e.shader(self.shader).unwrap_or(e.cgl.default_shader());
            e.set_shader(self.out, s);
        }
    }
}
