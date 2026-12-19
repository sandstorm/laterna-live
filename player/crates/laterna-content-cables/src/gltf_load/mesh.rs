//! gltfMesh: geometry from a primitive (normals, tangents, vertex colours) and its mesh.

use super::*;
use crate::cgl::{Cgl, Geometry, Mesh};
use gltf::json;
use std::rc::Rc;

// ---------------------------------------------------------------------------------------------
// gltfMesh: geometry from a primitive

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

/// Geometry while it is built: attributes as the JavaScript holds them (`None` = no attribute).
pub(super) struct Work {
    vertices: Vec<f32>,
    indices: Vec<u32>,
    normals: Option<Vec<f32>>,
    /// raw TANGENT data (vec4), stored with itemSize 3 by the geometry setter
    tangents: Option<Vec<f32>>,
    bitangents: Option<Vec<f32>>,
    tex: Option<Vec<f32>>,
    colors: Option<Vec<f32>>,
}

/// arr[i] for a typed array read as a number: undefined -> NaN
pub(super) fn at(a: &[f32], i: usize) -> f32 {
    a.get(i).copied().unwrap_or(f32::NAN)
}

/// one attribute of geom.unIndex()
pub(super) fn remap(data: &[f32], size: usize, idx: &[u32]) -> Vec<f32> {
    let mut out = Vec::with_capacity(idx.len() * size);
    for &i in idx {
        for k in 0..size {
            out.push(at(data, i as usize * size + k));
        }
    }
    out
}

/// vec3.normalize (stores f32)
pub(super) fn normalize(v: [f64; 3]) -> [f32; 3] {
    let mut len = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if len > 0.0 {
        len = 1.0 / len.sqrt();
    }
    [(v[0] * len) as f32, (v[1] * len) as f32, (v[2] * len) as f32]
}

pub(super) fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    let (a, b) = (a.map(|x| x as f64), b.map(|x| x as f64));
    [(a[1] * b[2] - a[2] * b[1]) as f32, (a[2] * b[0] - a[0] * b[2]) as f32, (a[0] * b[1] - a[1] * b[0]) as f32]
}

pub(super) fn vec3_at(a: &[f32], i: usize) -> [f32; 3] {
    [at(a, i * 3), at(a, i * 3 + 1), at(a, i * 3 + 2)]
}

impl Work {
    pub(super) fn from_geometry(g: &Geometry, colors: Option<Vec<f32>>) -> Work {
        let opt = |v: &Vec<f32>| if v.is_empty() { None } else { Some(v.clone()) };
        Work {
            vertices: g.vertices.clone(),
            indices: g.indices.clone(),
            normals: Some(g.normals.clone()),
            tangents: opt(&g.tangents),
            bitangents: opt(&g.bitangents),
            tex: opt(&g.tex_coords),
            colors,
        }
    }

    pub(super) fn into_geometry(self) -> Geometry {
        Geometry {
            vertices: self.vertices,
            indices: self.indices,
            normals: self.normals.unwrap_or_default(),
            tangents: self.tangents.unwrap_or_default(),
            bitangents: self.bitangents.unwrap_or_default(),
            tex_coords: self.tex.unwrap_or_default(),
        }
    }

    /// isIndexed()
    pub(super) fn is_indexed(&self) -> bool {
        self.vertices.is_empty() || !self.indices.is_empty()
    }

    /// geom.unIndex(false, dontCalcNormals): every attribute remapped with its itemSize
    pub(super) fn un_index(&mut self, calc_normals: bool) {
        let idx = std::mem::take(&mut self.indices);
        for (a, size) in [(&mut self.tex, 2), (&mut self.normals, 3), (&mut self.tangents, 3), (&mut self.bitangents, 3), (&mut self.colors, 4)] {
            if let Some(d) = a {
                *d = remap(d, size, &idx);
            }
        }
        // only whole triangles
        let tri = idx.len() / 3 * 3;
        self.vertices = remap(&self.vertices, 3, &idx[..tri]);
        if calc_normals {
            // calculateNormals() without options (on the now unindexed vertices)
            self.calculate_normals(true);
        }
    }

    /// geom.calculateNormals({ smooth })
    pub(super) fn calculate_normals(&mut self, smooth: bool) {
        if !smooth {
            self.un_index(true);
        }
        let calc = |t: [[f32; 3]; 3]| -> [f32; 3] {
            let u = [(t[0][0] - t[1][0]), (t[0][1] - t[1][1]), (t[0][2] - t[1][2])];
            let v = [(t[0][0] - t[2][0]), (t[0][1] - t[2][1]), (t[0][2] - t[2][2])];
            let n = cross(u, v);
            normalize(n.map(|x| x as f64))
        };
        let nv = self.vertices.len();
        if !self.is_indexed() {
            let mut norms = Vec::with_capacity(nv);
            for i in (0..nv).step_by(9) {
                let t = [vec3_at(&self.vertices[i..], 0), vec3_at(&self.vertices[i..], 1), vec3_at(&self.vertices[i..], 2)];
                let n = calc(t);
                for _ in 0..3 {
                    norms.extend(n);
                }
            }
            self.normals = Some(norms);
        } else {
            let mut normals = vec![0.0f32; nv];
            let idx = &self.indices;
            let tri = idx.len() / 3 * 3;
            let mut add = |vi: u32, n: [f32; 3]| {
                for k in 0..3 {
                    if let Some(x) = normals.get_mut(vi as usize * 3 + k) {
                        *x = (*x as f64 + n[k] as f64) as f32;
                    }
                }
            };
            for t in idx[..tri].chunks_exact(3) {
                let n = calc([vec3_at(&self.vertices, t[0] as usize), vec3_at(&self.vertices, t[1] as usize), vec3_at(&self.vertices, t[2] as usize)]);
                add(t[0], n);
                add(t[1], n);
                add(t[2], n);
            }
            for &vi in &idx[..tri] {
                let v = vec3_at(&normals, vi as usize);
                let n = normalize(v.map(|x| x as f64));
                for k in 0..3 {
                    if let Some(x) = normals.get_mut(vi as usize * 3 + k) {
                        *x = n[k];
                    }
                }
            }
            self.normals = Some(normals);
        }
    }

    /// geom.calcTangentsBitangents()
    pub(super) fn calc_tangents_bitangents(&mut self) {
        if self.vertices.is_empty() {
            return;
        }
        let normals = self.normals.clone().unwrap_or_default();
        if normals.is_empty() {
            return;
        }
        if self.tex.as_ref().map(|t| t.is_empty()).unwrap_or(true) {
            self.tex = Some(vec![0.0; self.vertices.len() / 3 * 2]);
        }
        if self.indices.is_empty() || self.indices.len() % 3 != 0 {
            return;
        }
        let vc = self.vertices.len() / 3;
        let tex = self.tex.as_ref().unwrap();
        // tempVertices[i] all reference the same sdir vector: the last triangle's value wins
        let mut used = vec![false; vc];
        let mut sdir = [0.0f32; 3];
        for t in self.indices.chunks_exact(3) {
            let (i1, i2, i3) = (t[0] as usize, t[1] as usize, t[2] as usize);
            let (v1, v2, v3) = (vec3_at(&self.vertices, i1), vec3_at(&self.vertices, i2), vec3_at(&self.vertices, i3));
            let w = |i: usize| [at(tex, i * 2) as f64, at(tex, i * 2 + 1) as f64];
            let (w1, w2, w3) = (w(i1), w(i2), w(i3));
            let d = |a: f32, b: f32| a as f64 - b as f64;
            let (x1, x2, y1, y2, z1, z2) = (d(v2[0], v1[0]), d(v3[0], v1[0]), d(v2[1], v1[1]), d(v3[1], v1[1]), d(v2[2], v1[2]), d(v3[2], v1[2]));
            let (s1, s2, t1, t2) = (w2[0] - w1[0], w3[0] - w1[0], w2[1] - w1[1], w3[1] - w1[1]);
            let r = 1.0 / (s1 * t2 - s2 * t1);
            sdir = [((t2 * x1 - t1 * x2) * r) as f32, ((t2 * y1 - t1 * y2) * r) as f32, ((t2 * z1 - t1 * z2) * r) as f32];
            for i in [i1, i2, i3] {
                if i < vc {
                    used[i] = true;
                }
            }
        }
        let mut tangents = vec![0.0f32; normals.len()];
        let mut bitangents = vec![0.0f32; normals.len()];
        for v in 0..vc {
            if !used[v] {
                continue;
            }
            let n = vec3_at(&normals, v);
            let dp = n[0] as f64 * sdir[0] as f64 + n[1] as f64 * sdir[1] as f64 + n[2] as f64 * sdir[2] as f64;
            let t1 = n.map(|x| (x as f64 * dp) as f32);
            let t2 = [sdir[0] as f64 - t1[0] as f64, sdir[1] as f64 - t1[1] as f64, sdir[2] as f64 - t1[2] as f64].map(|x| x as f32);
            let tan = normalize(t2.map(|x| x as f64));
            let bitan = cross(n, tan);
            for k in 0..3 {
                if let Some(x) = tangents.get_mut(v * 3 + k) {
                    *x = tan[k];
                }
                if let Some(x) = bitangents.get_mut(v * 3 + k) {
                    *x = bitan[k];
                }
            }
        }
        self.tangents = Some(tangents);
        self.bitangents = Some(bitangents);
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
