//! CG.Geometry: vertices and attributes as flat arrays.

/// Same fields as CG.Geometry (flat arrays).
#[derive(Default, Clone)]
pub struct Geometry {
    pub vertices: Vec<f32>,
    pub tex_coords: Vec<f32>,
    pub normals: Vec<f32>,
    pub tangents: Vec<f32>,
    pub bitangents: Vec<f32>,
    pub indices: Vec<u32>,
}

impl Geometry {
    /// CG.Geometry.buildFromFaces: one vertex per face corner, indices in order.
    pub fn from_faces(faces: &[[f32; 3]]) -> Geometry {
        let mut g = Geometry::default();
        for (i, f) in faces.iter().enumerate() {
            g.vertices.extend_from_slice(f);
            g.indices.push(i as u32);
        }
        g
    }

    /// CG.Geometry.mapTexCoords2d: with planar texture coordinates, x/y mapped into 0..1 over the bounding box.
    pub fn map_tex_coords_2d(mut self) -> Geometry {
        let n = self.vertices.len() / 3;
        let (mut minx, mut miny, mut maxx, mut maxy) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for i in 0..n {
            minx = minx.min(self.vertices[i * 3]);
            maxx = maxx.max(self.vertices[i * 3]);
            miny = miny.min(self.vertices[i * 3 + 1]);
            maxy = maxy.max(self.vertices[i * 3 + 1]);
        }
        self.tex_coords = Vec::with_capacity(n * 2);
        for i in 0..n {
            self.tex_coords.push((self.vertices[i * 3] - minx) / (maxx - minx));
            self.tex_coords.push(1.0 - (self.vertices[i * 3 + 1] - miny) / (maxy - miny));
        }
        self
    }
}

/// CG.Geometry.unIndex() (+ calculateNormals on the unindexed result) for the wireframe copy.
pub(super) fn wireframe_geometry(src: &Geometry) -> Geometry {
    if src.indices.is_empty() {
        return src.clone();
    }
    let n = src.vertices.len() / 3;
    let pick = |data: &[f32], size: usize| -> Vec<f32> {
        if data.len() < n * size {
            return vec![];
        }
        src.indices.iter().flat_map(|&i| data[i as usize * size..i as usize * size + size].iter().copied()).collect()
    };
    let mut g = Geometry { vertices: pick(&src.vertices, 3), tex_coords: pick(&src.tex_coords, 2), tangents: pick(&src.tangents, 3), bitangents: pick(&src.bitangents, 3), ..Default::default() };
    // calculateNormals, unindexed: one face normal per triangle, normalize(cross(v0 - v1, v0 - v2))
    for t in g.vertices.chunks_exact(9) {
        let u = [t[0] - t[3], t[1] - t[4], t[2] - t[5]];
        let v = [t[0] - t[6], t[1] - t[7], t[2] - t[8]];
        let mut nv = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let len = (nv[0] * nv[0] + nv[1] * nv[1] + nv[2] * nv[2]).sqrt();
        if len > 0.0 {
            nv = nv.map(|x| x / len);
        }
        for _ in 0..3 {
            g.normals.extend(nv);
        }
    }
    g
}
