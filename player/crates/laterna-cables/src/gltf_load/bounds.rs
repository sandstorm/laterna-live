//! CG.BoundingBox and the scene bounds (Gltf::calc_bounds).

use super::*;
use crate::glm::{self, Mat4};

/// Number.MAX_VALUE
pub(super) const MAX_VALUE: f64 = f64::MAX;

// ---------------------------------------------------------------------------------------------
// CG.BoundingBox

#[derive(Clone, Debug)]
pub struct BBox {
    pub max: [f64; 3],
    pub min: [f64; 3],
    pub center: [f64; 3],
    pub size: [f64; 3],
    max_axis: f64,
    first: bool,
}

impl Default for BBox {
    fn default() -> BBox {
        BBox { max: [-0.0; 3], min: [0.0; 3], center: [0.0; 3], size: [0.0; 3], max_axis: 0.0, first: true }
    }
}

impl BBox {
    /// new BoundingBox(geom)
    pub fn from_vertices(v: &[f32]) -> BBox {
        let mut b = BBox::default();
        for p in v.chunks_exact(3) {
            b.apply_pos(p[0] as f64, p[1] as f64, p[2] as f64);
        }
        b.calc_center_size();
        b
    }
    /// get maxAxis: `this._maxAxis || 1`
    pub fn max_axis(&self) -> f64 {
        if self.max_axis == 0.0 || self.max_axis.is_nan() {
            1.0
        } else {
            self.max_axis
        }
    }
    pub fn apply_pos(&mut self, x: f64, y: f64, z: f64) {
        for c in [x, y, z] {
            if c == MAX_VALUE || c == -MAX_VALUE || !c.is_finite() {
                return; // also utils.isNumeric
            }
        }
        if self.first {
            self.max = [x, y, z];
            self.min = [x, y, z];
            self.first = false;
            return;
        }
        let p = [x, y, z];
        for i in 0..3 {
            self.max[i] = js_max(self.max[i], p[i]);
            self.min[i] = js_min(self.min[i], p[i]);
        }
    }
    pub fn apply_bbox(&mut self, bb: &BBox) {
        self.apply_pos(bb.max[0], bb.max[1], bb.max[2]);
        self.apply_pos(bb.min[0], bb.min[1], bb.min[2]);
        self.calc_center_size();
    }
    pub(super) fn calc_center_size(&mut self) {
        if self.first {
            return;
        }
        for i in 0..3 {
            self.size[i] = self.max[i] - self.min[i];
            self.center[i] = (self.min[i] + self.max[i]) / 2.0;
        }
        self.max_axis = js_max(self.size[2], js_max(self.size[0], self.size[1]));
    }
    /// copy(): new BoundingBox(this)
    pub fn copy(&self) -> BBox {
        let mut b = BBox::default();
        b.apply_bbox(self);
        b
    }
    /// mulMat4: only the two corners are transformed
    pub fn mul_mat4(&mut self, m: &Mat4) {
        if self.first {
            self.max = [0.0; 3];
            self.min = [0.0; 3];
            self.first = false;
        }
        self.max = transform_mat4(self.max, m);
        self.min = transform_mat4(self.min, m);
        self.calc_center_size();
    }
}

impl Gltf {
    pub(super) fn calc_bounds(&self, i: usize, mat: Option<&Mat4>, bounds: &mut BBox, points: &mut Vec<f64>) {
        let node = &self.nodes[i];
        let local = glm::multiply(&mat.copied().unwrap_or(glm::identity()), &node.mat);
        if let Some(m) = node.mesh {
            // v5: one box per instance (localMat * instance matrix)
            let num = node.instancer.as_ref().map_or(1, |v| v.len() / 16);
            for k in 0..num {
                let mut bb = self.meshes[m].bounds.copy();
                match &node.instancer {
                    Some(v) => {
                        let im: Mat4 = v[k * 16..k * 16 + 16].try_into().unwrap();
                        bb.mul_mat4(&glm::multiply(&local, &im));
                    }
                    None => bb.mul_mat4(&local),
                }
                bounds.apply_bbox(&bb);
                // `bounds.changed` is true unless max is -MAX_VALUE
                let or0 = |v: f64| if v.is_nan() || v == 0.0 { 0.0 } else { v };
                points.extend([bb.min[0], bb.min[1], bb.min[2], bb.max[0], bb.max[1], bb.max[2]].map(or0));
            }
        }
        for &c in &node.children {
            if c < self.nodes.len() {
                self.calc_bounds(c, Some(&local), bounds, points);
                let b = bounds.clone();
                bounds.apply_bbox(&b);
            }
        }
    }
}
