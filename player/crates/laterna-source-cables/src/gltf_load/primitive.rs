//! A glTF primitive as gltfMesh builds it: its geometry, vertex colours and material, and its mesh.

use std::rc::Rc;
use gltf::json;
use crate::cgl::{Cgl, Geometry, Mesh};
use super::*;
use super::work::{Work, at, cross, normalize};

pub(super) const LINES: u32 = 0x0001;

impl Prim {
    /// the material part of the gltfMesh constructor (v4): baseColorFactor as is (undefined when
    /// absent), metallic/roughness 1 when absent and null (no override) when 0
    pub(super) fn material_props(&mut self, raw: &[serde_json::Value]) {
        let Some(pbr) = self.material.and_then(|i| raw.get(i)).and_then(|m| m.get("pbrMetallicRoughness")) else {
            return;
        };
        self.mat_diffuse = pbr.get("baseColorFactor").and_then(|v| v.as_array()).map(|a| {
            let c = |i: usize| a.get(i).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
            [c(0), c(1), c(2), c(3)]
        });
        let factor = |k: &str| match pbr.get(k) {
            None => Some(1.0),
            Some(v) => v.as_f64().filter(|x| *x != 0.0 && !x.is_nan()).map(|x| x as f32),
        };
        self.mat_metal = factor("metallicFactor");
        self.mat_rough = factor("roughnessFactor");
    }

    /// gltfMesh.render: op.patch.cg.createMesh(geom, { glPrimitive })
    pub(super) fn create_mesh(&self, cgl: &mut Cgl) -> Mesh {
        let g = &self.geom;
        let mut colors = self.vertex_colors.clone();
        let unindexed;
        // WebGL index limit: big indexed meshes are drawn from an unindexed copy
        let g: &Geometry = if g.vertices.len() / 3 > 64000 && !g.indices.is_empty() {
            let mut w = Work::from_geometry(g, colors.take());
            w.un_index(false);
            colors = w.colors.take();
            unindexed = w.into_geometry();
            &unindexed
        } else {
            g
        };
        let mut mesh = Mesh::new(&cgl.gl, g);
        cgl.state.vao = 0;
        mesh.prim = match self.primitive {
            4 => Some(laterna_base_gl::TRIANGLES),
            1 => Some(LINES),
            3 => Some(laterna_base_gl::LINE_STRIP),
            0 => Some(laterna_base_gl::POINTS),
            _ => None,
        };
        if let Some(c) = colors {
            if let Some(slot) = crate::cgl::attribute_slot("attrVertColor") {
                mesh.set_vertex_attribute(&cgl.gl, slot, &c, 4);
                cgl.state.vao = 0;
            }
        }
        for (name, data) in [("attrJoints", &self.joints), ("attrWeights", &self.skin_weights)] {
            if let Some(d) = data {
                mesh.set_vertex_attribute(&cgl.gl, crate::cgl::attribute_slot(name).unwrap(), d, 4);
                cgl.state.vao = 0;
            }
        }
        if self.morph.is_some() {
            // mesh.addVertexNumbers
            let nums: Vec<f32> = (0..g.vertices.len() / 3).map(|i| i as f32).collect();
            mesh.set_vertex_attribute(&cgl.gl, crate::cgl::attribute_slot("attrVertIndex").unwrap(), &nums, 1);
            cgl.state.vao = 0;
        }
        mesh
    }
}

/// gltfMesh constructor + fillGeomAttribs + setGeom
pub(super) fn build_prim(p: &json::mesh::Primitive, acc: &[AccBuf], opts: LoadOptions) -> Prim {
    use json::mesh::Semantic as S;
    use json::validation::Checked;
    let primitive = match &p.mode {
        Checked::Valid(m) => m.as_gl_enum(),
        _ => 4,
    };
    let get = |s: S| -> Option<&AccBuf> {
        p.attributes.get(&Checked::Valid(s)).and_then(|i| acc.get(i.value()))
    };
    let mut w = Work {
        vertices: get(S::Positions).map(|a| a.floats()).unwrap_or_default(),
        indices: p.indices.and_then(|i| acc.get(i.value())).map(|a| a.floats().iter().map(|&x| x as u32).collect()).unwrap_or_default(),
        normals: get(S::Normals).map(|a| a.floats()),
        tangents: get(S::Tangents).map(|a| a.floats()),
        bitangents: None,
        tex: get(S::TexCoords(0)).map(|a| a.floats()),
        colors: get(S::Colors(0)).map(calc_vertex_colors),
    };

    // setGeom
    let normals = w.normals.get_or_insert_with(Vec::new);
    if opts.normals_xzy {
        for i in (0..normals.len().saturating_sub(2)).step_by(3) {
            let t = normals[i + 2];
            normals[i + 2] = normals[i + 1];
            normals[i + 1] = -t;
        }
    }
    if opts.vertices_xzy {
        let v = &mut w.vertices;
        for i in (0..v.len().saturating_sub(2)).step_by(3) {
            let t = v[i + 2];
            v[i + 2] = -v[i + 1];
            v[i + 1] = t;
        }
    }
    if primitive == 4 {
        if opts.calc_normals == CalcNormals::ForceSmooth {
            w.calculate_normals(true);
        } else if w.normals.as_ref().map(|n| n.is_empty()).unwrap_or(true) && opts.calc_normals == CalcNormals::Auto {
            w.calculate_normals(false);
        }
        // no biTangents yet: convert the vec4 tangents (or none) into tangents + biTangents
        let mut ok = true;
        if w.bitangents.as_ref().map(|b| b.is_empty()).unwrap_or(true) {
            let tangents = w.tangents.clone().unwrap_or_default();
            if tangents.len() % 4 != 0 {
                ok = false; // new Float32Array(fraction) throws, caught by setGeom
            } else {
                let normals = w.normals.clone().unwrap_or_default();
                let mut t3 = vec![0.0f32; tangents.len() / 4 * 3];
                let mut b3 = vec![0.0f32; tangents.len() / 4 * 3];
                for i in (0..tangents.len()).step_by(4) {
                    let idx = i / 4 * 3;
                    let norm = [at(&normals, idx), at(&normals, idx + 1), at(&normals, idx + 2)];
                    let mut tan = [tangents[i], tangents[i + 1], tangents[i + 2]];
                    let mut b = cross(norm, tan);
                    // v5: exporters write tangents parallel to the normal for faces with collapsed uvs
                    if opts.v5 && (b.iter().map(|&x| x as f64 * x as f64).sum::<f64>()).sqrt() < 0.0001 {
                        let axis = if (norm[0] as f64).abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
                        tan = normalize(cross(norm, axis).map(|x| x as f64));
                        b = cross(norm, tan);
                    }
                    let tw = tangents[i + 3] as f64;
                    let b = normalize([b[0] as f64 / tw, b[1] as f64 / tw, b[2] as f64 / tw].map(|x| x as f32 as f64));
                    b3[idx..idx + 3].copy_from_slice(&b);
                    t3[idx..idx + 3].copy_from_slice(&tan);
                }
                w.tangents = Some(t3);
                w.bitangents = Some(b3);
            }
        }
        let no_tangents = w.tangents.as_ref().map(|t| t.is_empty()).unwrap_or(true);
        let calc = if opts.v5 { no_tangents && opts.calc_normals != CalcNormals::Never } else { no_tangents || opts.calc_normals != CalcNormals::Never };
        if ok && calc {
            w.calc_tangents_bitangents();
        }
    }
    let bounds = BBox::from_vertices(&w.vertices);
    let colors = w.colors.take();
    Prim {
        geom: Rc::new(w.into_geometry()),
        vertex_colors: colors,
        primitive,
        material: p.material.map(|m| m.value()),
        bounds,
        mesh: None,
        inst_key: None,
        morph: morph_data(p, acc, opts.v5),
        weights: None,
        joints: p.attributes.get(&json::validation::Checked::Valid(json::mesh::Semantic::Joints(0))).and_then(|i| acc.get(i.value())).map(|a| a.floats()),
        skin_weights: p.attributes.get(&json::validation::Checked::Valid(json::mesh::Semantic::Weights(0))).and_then(|i| acc.get(i.value())).map(|a| a.floats()),
        mat_diffuse: None,
        mat_metal: None,
        mat_rough: None,
        orig_diffuse: None,
        orig_metal: None,
        orig_rough: None,
    }
}

/// gltfMesh._linearToSrgb
pub(super) fn linear_to_srgb(x: f64) -> f64 {
    if x <= 0.0 {
        0.0
    } else if x >= 1.0 {
        1.0
    } else if x < 0.0031308 {
        x * 12.92
    } else {
        x.powf(1.0 / 2.2) * 1.055 - 0.055
    }
}

/// gltfMesh.calcVertexColors: floats > 1 are divided by 65535, shorts by 65535; other integer
/// arrays are converted in place (and stay integers); vec3 float colours get alpha 1.
pub(super) fn calc_vertex_colors(a: &AccBuf) -> Vec<f32> {
    let mut v: Vec<f32> = match &a.data {
        AccData::F32(f) => {
            let div = f.iter().any(|&x| x > 1.0);
            f.iter().map(|&x| if div { (x as f64 / 65535.0) as f32 } else { x }).collect()
        }
        AccData::U16(s) => s.iter().map(|&x| (x as f64 / 65535.0) as f32).collect(),
        _ => vec![],
    };
    match &a.data {
        AccData::F32(_) | AccData::U16(_) => {
            for x in &mut v {
                *x = linear_to_srgb(*x as f64) as f32;
            }
        }
        // in-place on the integer array: values truncate back to integers
        AccData::U8(b) => v = b.iter().map(|&x| linear_to_srgb(x as f64).trunc() as f32).collect(),
        AccData::I8(b) => v = b.iter().map(|&x| linear_to_srgb(x as f64).trunc() as f32).collect(),
        AccData::U32(b) => v = b.iter().map(|&x| linear_to_srgb(x as f64).trunc() as f32).collect(),
        AccData::Null => {}
    }
    if a.cbl_stride == 3 {
        let mut c = Vec::with_capacity(v.len() / 3 * 4);
        for p in v.chunks_exact(3) {
            c.extend_from_slice(p);
            c.push(1.0);
        }
        v = c;
    }
    v
}
