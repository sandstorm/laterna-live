//! A primitive's geometry while it is worked on: un-indexed, normals and tangents calculated (gltfMesh).

use crate::cgl::Geometry;

/// Geometry while it is built: attributes as the JavaScript holds them (`None` = no attribute).
pub(super) struct Work {
    pub(super) vertices: Vec<f32>,
    pub(super) indices: Vec<u32>,
    pub(super) normals: Option<Vec<f32>>,
    /// raw TANGENT data (vec4), stored with itemSize 3 by the geometry setter
    pub(super) tangents: Option<Vec<f32>>,
    pub(super) bitangents: Option<Vec<f32>>,
    pub(super) tex: Option<Vec<f32>>,
    pub(super) colors: Option<Vec<f32>>,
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
