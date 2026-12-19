//! Ops.Graphics.Geometry.GeometryUnIndex (formerly Ops.Gl.Geometry.GeometryUnIndex)

use std::rc::Rc;
use crate::cgl::Geometry;
use crate::engine::{Builder, Engine, Op, PortId, Value};
use super::geometry_ports::geometry;

struct GeometryUnIndex {
    geometry: PortId,
    result: PortId,
}

pub fn geometry_unindex(b: &mut Builder) -> Box<dyn Op> {
    Box::new(GeometryUnIndex { geometry: b.in_object("Geometry"), result: b.out_object("Result") })
}

/// geom.copy().unIndex(false, true): one vertex per index, no indices, normals not recalculated
fn unindex(g: &Geometry) -> Geometry {
    let gather = |data: &[f32], size: usize| -> Vec<f32> {
        if data.is_empty() {
            return vec![];
        }
        let mut out = Vec::with_capacity(g.indices.len().div_ceil(3) * 3 * size);
        for i in (0..g.indices.len()).step_by(3) {
            for s in 0..3 {
                for k in 0..size {
                    let v = g.indices.get(i + s).and_then(|&ix| data.get(ix as usize * size + k));
                    out.push(v.copied().unwrap_or(f32::NAN));
                }
            }
        }
        out
    };
    Geometry {
        vertices: gather(&g.vertices, 3),
        tex_coords: gather(&g.tex_coords, 2),
        normals: gather(&g.normals, 3),
        tangents: gather(&g.tangents, 3),
        bitangents: gather(&g.bitangents, 3),
        indices: vec![],
    }
}

impl Op for GeometryUnIndex {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        match geometry(e, self.geometry) {
            Some(g) => {
                // isIndexed(): an empty geometry counts as indexed
                if !g.vertices.is_empty() && g.indices.is_empty() {
                    e.set(self.result, Value::Obj(g));
                } else {
                    e.set(self.result, Value::Obj(Rc::new(unindex(&g))));
                }
            }
            None => e.set(self.result, Value::None),
        }
    }
}
