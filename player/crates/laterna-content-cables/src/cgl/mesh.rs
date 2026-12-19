//! CGL.Mesh: a geometry uploaded to buffers and a VAO, attribute slots fixed by name.

use super::*;
use laterna_base_gl::{self as gl, Gl, GLuint};
use std::ffi::c_void;

/// Fixed attribute slots, bound by name before linking each program.
/// instMat is a mat4 and takes slots 6..9.
/// GLES has 16 slots, so attributes that never meet in one program share a slot: instColor /
/// instTexCoords (MeshInstancer) with the TextMesh attributes attrTexOffsets / attrTexSize, and
/// attrBarycentric (wireframe copies) with attrPointSize (point clouds).
/// attrWeights / attrJoints (glTF skins) share 11 / 12 with the TextMesh attributes.
pub(super) const ATTRIBUTES: [(&str, GLuint); 18] = [
    ("vPosition", 0), ("attrTexCoord", 1), ("attrVertNormal", 2), ("attrVertIndex", 3), ("attrTangent", 4), ("attrBiTangent", 5),
    ("instMat", 6), ("attrTexOffsets", 10), ("attrTexSize", 11), ("attrTexPos", 12), ("instanceIndex", 13),
    ("instColor", 10), ("instTexCoords", 11), ("attrPointSize", 14), ("attrVertColor", 15),
    ("attrBarycentric", BARYCENTRIC_SLOT),
    ("attrWeights", 11), ("attrJoints", 12),
];
/// attrBarycentric: set on the unindexed copy of a mesh drawn with a wireframe shader
const BARYCENTRIC_SLOT: GLuint = 14;

/// Attribute slot for instanced data, by cables attribute name.
pub fn attribute_slot(name: &str) -> Option<GLuint> {
    ATTRIBUTES.iter().find(|(n, _)| *n == name).map(|(_, s)| *s)
}

/// Its vertex array and buffers are deleted with it (or by `dispose` before).
pub struct Mesh {
    gl: Gl,
    pub(super) vao: GLuint,
    buffers: Vec<GLuint>,
    pub(super) count: i32,
    pub(super) indexed: bool,
    /// mesh.setNumInstances: 0 = not instanced
    pub instances: i32,
    instance_buffers: Vec<(GLuint, GLuint)>, // (slot, buffer), also extra per-vertex attributes
    /// mesh._glPrimitive (e.g. POINTS for point clouds); the shader's glPrimitive wins
    pub prim: Option<gl::GLenum>,
    /// the geometry, kept for the unindexed barycentric copy a wireframe shader draws
    source: Option<Box<Geometry>>,
    pub(super) wire: std::cell::RefCell<Option<Box<Mesh>>>,
}

impl Mesh {
    /// `new CGL.Mesh`.
    pub fn new(gl: &Gl, g: &Geometry) -> Mesh {
        Mesh::with_geom(gl, g)
    }

    /// GL buffers for what cables does with `mesh.setGeom` on an existing mesh.
    pub fn with_geom(gl: &Gl, g: &Geometry) -> Mesh {
        let mut vao = 0;
        let mut buffers = Vec::new();
        let n = g.vertices.len() / 3;
        let vertex_index: Vec<f32> = (0..n).map(|i| i as f32).collect();
        unsafe {
            (gl.GenVertexArrays)(1, &mut vao);
            (gl.BindVertexArray)(vao);
            let attrs: [(&[f32], i32); 6] = [(&g.vertices, 3), (&g.tex_coords, 2), (&g.normals, 3), (&vertex_index, 1), (&g.tangents, 3), (&g.bitangents, 3)];
            for (slot, (data, size)) in attrs.iter().enumerate() {
                if data.len() < n * *size as usize || n == 0 {
                    (gl.DisableVertexAttribArray)(slot as GLuint);
                    continue;
                }
                let mut b = 0;
                (gl.GenBuffers)(1, &mut b);
                (gl.BindBuffer)(gl::ARRAY_BUFFER, b);
                (gl.BufferData)(gl::ARRAY_BUFFER, (data.len() * 4) as isize, data.as_ptr() as *const c_void, gl::STATIC_DRAW);
                (gl.EnableVertexAttribArray)(slot as GLuint);
                (gl.VertexAttribPointer)(slot as GLuint, *size, gl::FLOAT, 0, 0, std::ptr::null());
                buffers.push(b);
            }
            let indexed = !g.indices.is_empty();
            if indexed {
                let mut b = 0;
                (gl.GenBuffers)(1, &mut b);
                (gl.BindBuffer)(gl::ELEMENT_ARRAY_BUFFER, b);
                (gl.BufferData)(gl::ELEMENT_ARRAY_BUFFER, (g.indices.len() * 4) as isize, g.indices.as_ptr() as *const c_void, gl::STATIC_DRAW);
                buffers.push(b);
            }
            (gl.BindVertexArray)(0);
            Mesh { gl: *gl, vao, buffers, count: if indexed { g.indices.len() as i32 } else { n as i32 }, indexed, instances: 0, instance_buffers: vec![], prim: None, source: Some(Box::new(g.clone())), wire: Default::default() }
        }
    }

    /// mesh.setAttribute(name, data, itemSize, {instanced: true}); itemSize 16 = mat4
    pub fn set_instanced(&mut self, gl: &Gl, slot: GLuint, data: &[f32], item_size: i32) {
        self.attribute(gl, slot, data, item_size, 1);
    }

    /// mesh.setAttribute(name, data, itemSize) for a per-vertex attribute outside the geometry
    /// basics (vertex colours, point sizes). Empty data disables the slot (the shader then reads
    /// the default attribute value, as when cables has no such attribute).
    pub fn set_vertex_attribute(&mut self, gl: &Gl, slot: GLuint, data: &[f32], item_size: i32) {
        if data.is_empty() {
            unsafe {
                (gl.BindVertexArray)(self.vao);
                (gl.DisableVertexAttribArray)(slot);
                (gl.BindVertexArray)(0);
            }
            return;
        }
        self.attribute(gl, slot, data, item_size, 0);
    }

    /// Number of indices (indexed) or vertices drawn: mesh.setNumIndices / setNumVertices
    pub fn count(&self) -> i32 {
        self.count
    }
    pub fn set_count(&mut self, n: i32) {
        self.count = n.max(0);
    }
    pub fn indexed(&self) -> bool {
        self.indexed
    }

    fn attribute(&mut self, gl: &Gl, slot: GLuint, data: &[f32], item_size: i32, divisor: GLuint) {
        unsafe {
            (gl.BindVertexArray)(self.vao);
            let buf = match self.instance_buffers.iter().find(|(s, _)| *s == slot) {
                Some((_, b)) => *b,
                None => {
                    let mut b = 0;
                    (gl.GenBuffers)(1, &mut b);
                    self.instance_buffers.push((slot, b));
                    self.buffers.push(b);
                    b
                }
            };
            (gl.BindBuffer)(gl::ARRAY_BUFFER, buf);
            (gl.BufferData)(gl::ARRAY_BUFFER, (data.len() * 4) as isize, data.as_ptr() as *const c_void, gl::STATIC_DRAW);
            let columns = if item_size == 16 { 4 } else { 1 };
            let size = if item_size == 16 { 4 } else { item_size };
            for c in 0..columns {
                let s = slot + c as GLuint;
                (gl.EnableVertexAttribArray)(s);
                (gl.VertexAttribPointer)(s, size, gl::FLOAT, 0, item_size * 4, (c * 16) as *const c_void);
                (gl.VertexAttribDivisor)(s, divisor);
            }
            (gl.BindVertexArray)(0);
        }
    }

    pub fn dispose(&mut self, gl: &Gl) {
        if let Some(mut w) = self.wire.borrow_mut().take() {
            w.dispose(gl);
        }
        unsafe {
            (gl.DeleteBuffers)(self.buffers.len() as i32, self.buffers.as_ptr());
            (gl.DeleteVertexArrays)(1, &self.vao);
        }
        self.buffers.clear();
        self.instance_buffers.clear();
        self.vao = 0;
    }

    /// mesh.render with shader.wireframe: draws an unindexed copy (geom.unIndex(), which
    /// recalculates flat normals) with attrBarycentric (geom.calcBarycentric()).
    pub(super) fn wireframe(&self, gl: &Gl) -> std::cell::Ref<'_, Option<Box<Mesh>>> {
        if self.wire.borrow().is_none() {
            if let Some(src) = &self.source {
                // the same CGL.Mesh draws a copy of its geometry (geom.copy(), once): no new mesh
                let g = wireframe_geometry(src);
                let mut m = Mesh::with_geom(gl, &g);
                m.source = None;
                // calcBarycentric: vertex k gets component k % 3 set
                let bary: Vec<f32> = (0..g.vertices.len()).map(|i| if i % 3 == (i / 3) % 3 { 1.0 } else { 0.0 }).collect();
                unsafe {
                    (gl.BindVertexArray)(m.vao);
                    let mut b = 0;
                    (gl.GenBuffers)(1, &mut b);
                    (gl.BindBuffer)(gl::ARRAY_BUFFER, b);
                    (gl.BufferData)(gl::ARRAY_BUFFER, (bary.len() * 4) as isize, bary.as_ptr() as *const c_void, gl::STATIC_DRAW);
                    (gl.EnableVertexAttribArray)(BARYCENTRIC_SLOT);
                    (gl.VertexAttribPointer)(BARYCENTRIC_SLOT, 3, gl::FLOAT, 0, 0, std::ptr::null());
                    (gl.BindVertexArray)(0);
                    m.buffers.push(b);
                }
                *self.wire.borrow_mut() = Some(Box::new(m));
            }
        }
        self.wire.borrow()
    }
}

impl Drop for Mesh {
    fn drop(&mut self) {
        if self.vao != 0 {
            let gl = self.gl;
            self.dispose(&gl);
        }
    }
}
