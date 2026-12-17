//! The glTF runtime of Ops.Gl.GLTF.GltfScene_v4 (att_inc_gltf.js, att_inc_node.js,
//! att_inc_meshGroup.js, att_inc_mesh.js) and the CG.BoundingBox / CG.Geometry helpers it uses.
//!
//! The `gltf` crate reads the .glb container and the typed JSON; accessor data, geometry and
//! node matrices are built the way the JavaScript does it (including its quirks: accessors
//! without a bufferView are not counted, normalized integer attributes stay raw, bounding boxes
//! transform only their min/max corners, calcTangentsBitangents uses one shared sdir vector).
//!
//! Morph targets (GltfTargetsRenderer: a float texture of the targets, a "gltftarget" module), skins
//! (GltfSkin: bone matrices as a mat4[] uniform) and node animations (cables Anims per component) are
//! ported. Not ported: Draco (the op shows an error until a Draco op exists; nodes stay empty).

use crate::cgl::{Cgl, Geometry, Mesh, UniformValue};
use crate::glm::{self, Mat4};
use gltf::json;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

/// Number.MAX_VALUE
const MAX_VALUE: f64 = f64::MAX;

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
    fn calc_center_size(&mut self) {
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

/// Math.max / Math.min (NaN wins; +0 > -0)
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { b } else { a }
    } else {
        a.max(b)
    }
}
fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else {
        a.min(b)
    }
}

/// vec3.transformMat4 on a plain array (f64)
fn transform_mat4(a: [f64; 3], m: &Mat4) -> [f64; 3] {
    let m = m.map(|x| x as f64);
    let (x, y, z) = (a[0], a[1], a[2]);
    let mut w = m[3] * x + m[7] * y + m[11] * z + m[15];
    if w == 0.0 || w.is_nan() {
        w = 1.0;
    }
    [(m[0] * x + m[4] * y + m[8] * z + m[12]) / w, (m[1] * x + m[5] * y + m[9] * z + m[13]) / w, (m[2] * x + m[6] * y + m[10] * z + m[14]) / w]
}

/// mat4.fromQuat
pub fn from_quat(q: [f32; 4]) -> Mat4 {
    let [x, y, z, w] = q.map(|v| v as f64);
    let (x2, y2, z2) = (x + x, y + y, z + z);
    let (xx, yx, yy) = (x * x2, y * x2, y * y2);
    let (zx, zy, zz) = (z * x2, z * y2, z * z2);
    let (wx, wy, wz) = (w * x2, w * y2, w * z2);
    [
        1.0 - yy - zz, yx + wz, zx - wy, 0.0,
        yx - wz, 1.0 - xx - zz, zy + wx, 0.0,
        zx + wy, zy - wx, 1.0 - xx - yy, 0.0,
        0.0, 0.0, 0.0, 1.0,
    ]
    .map(|v| v as f32)
}

// ---------------------------------------------------------------------------------------------
// accessor buffers (parseGltf)

#[derive(Clone)]
enum AccData {
    F32(Vec<f32>),
    U32(Vec<u32>),
    U16(Vec<u16>),
    U8(Vec<u8>),
    I8(Vec<i8>),
    /// unknown component type (SHORT): the JavaScript pushes null
    Null,
}

#[derive(Clone)]
struct AccBuf {
    data: AccData,
    /// dataBuff.cblStride: numComps for 4-byte types, the byte stride for the others
    cbl_stride: usize,
}

impl AccBuf {
    fn floats(&self) -> Vec<f32> {
        match &self.data {
            AccData::F32(v) => v.clone(),
            AccData::U32(v) => v.iter().map(|&x| x as f32).collect(),
            AccData::U16(v) => v.iter().map(|&x| x as f32).collect(),
            AccData::U8(v) => v.iter().map(|&x| x as f32).collect(),
            AccData::I8(v) => v.iter().map(|&x| x as f32).collect(),
            AccData::Null => vec![],
        }
    }
}

fn num_comps(t: &json::validation::Checked<json::accessor::Type>) -> usize {
    use json::accessor::Type;
    match t {
        json::validation::Checked::Valid(Type::Scalar) => 1,
        json::validation::Checked::Valid(Type::Vec2) => 2,
        json::validation::Checked::Valid(Type::Vec3) => 3,
        json::validation::Checked::Valid(Type::Vec4) => 4,
        json::validation::Checked::Valid(Type::Mat4) => 16,
        _ => 0, // console.error("unknown accessor type")
    }
}

/// The accessor loop of parseGltf: reads from the BIN chunk with the view's byteStride.
/// DataView reads out of range throw in the browser (the whole load fails): Err here.
fn read_accessors(root: &json::Root, bin: &[u8]) -> Result<Vec<AccBuf>, String> {
    use json::accessor::ComponentType as C;
    let mut out = vec![];
    if root.buffer_views.is_empty() {
        return Ok(out); // `if (views)`
    }
    for acc in &root.accessors {
        let Some(view) = acc.buffer_view.and_then(|v| root.buffer_views.get(v.value())) else { continue };
        let nc = num_comps(&acc.type_);
        let num = acc.count.0 as usize * nc;
        let mut pos = view.byte_offset.map(|o| o.0 as usize).unwrap_or(0) + acc.byte_offset.map(|o| o.0 as usize).unwrap_or(0);
        let view_stride = view.byte_stride.map(|s| s.0).unwrap_or(0);
        let ct = match &acc.component_type {
            json::validation::Checked::Valid(t) => Some(t.0),
            _ => None,
        };
        let size = match ct {
            Some(C::F32) | Some(C::U32) => 4,
            Some(C::U16) => 2,
            Some(C::U8) | Some(C::I8) => 1,
            _ => 0,
        };
        if size == 0 {
            out.push(AccBuf { data: AccData::Null, cbl_stride: 0 });
            continue;
        }
        let stride = if view_stride == 0 { size } else { view_stride };
        let mut bytes: Vec<&[u8]> = Vec::with_capacity(num);
        for j in 0..num {
            let b = bin.get(pos..pos + size).ok_or_else(|| format!("accessor read out of range at {}", pos))?;
            bytes.push(b);
            if stride != size && (j + 1) % nc == 0 {
                pos = (pos + stride).wrapping_sub(nc * size);
            }
            pos += size;
        }
        let data = match ct.unwrap() {
            C::F32 => AccData::F32(bytes.iter().map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()),
            C::U32 => AccData::U32(bytes.iter().map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()),
            C::U16 => AccData::U16(bytes.iter().map(|b| u16::from_le_bytes([b[0], b[1]])).collect()),
            C::U8 => AccData::U8(bytes.iter().map(|b| b[0]).collect()),
            _ => AccData::I8(bytes.iter().map(|b| b[0] as i8).collect()),
        };
        let cbl_stride = if size == 4 { nc } else { stride };
        out.push(AccBuf { data, cbl_stride });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------------------------
// the scene

#[derive(Clone, Copy, PartialEq)]
pub enum CalcNormals {
    Auto,
    /// "Force Smooth", or a value that is == false (old patches saved `false`)
    ForceSmooth,
    Never,
    Other,
}

#[derive(Clone, Copy)]
pub struct LoadOptions {
    /// "Normals Format" X-ZY
    pub normals_xzy: bool,
    /// "Vertices Format" XZ-Y
    pub vertices_xzy: bool,
    pub calc_normals: CalcNormals,
    /// GltfScene_v5's setGeom: collapsed bitangents get a substitute tangent; tangents are only
    /// calculated when the file has none. Also GltfMaterial / textures.
    pub v5: bool,
    /// v5 "Set gl states" (read by GltfMaterial's constructor)
    pub set_gl_states: bool,
    /// v5 "Use GPU Instancing" (read when the nodes are made)
    pub gpu_instancing: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum AnimPath {
    Translation,
    Rotation,
    Scale,
    Weights,
}

/// the Anims of one channel (one per component) and their defaultEasing
#[derive(Clone)]
pub struct AnimTrack {
    pub anims: Vec<crate::anim::Anim>,
    pub easing: u32,
}

pub struct Node {
    /// node.skin and its GltfSkin modifier (skinRenderer)
    skin: Option<usize>,
    skin_mod: Option<crate::shadermod::ShaderModifier>,
    /// _animActions: name -> (path, track); the tracks played (_animTrans/_animRot/_animScale/animWeights)
    anim_actions: Vec<(String, Vec<(AnimPath, AnimTrack)>)>,
    anim_trans: Option<AnimTrack>,
    anim_rot: Option<AnimTrack>,
    anim_scale: Option<AnimTrack>,
    pub anim_weights: Option<AnimTrack>,
    /// node.weights (from animWeights at the last transform)
    pub weights: Vec<f64>,
    /// _animMat (None without animation): modelMatLocal
    pub anim_mat: Option<Mat4>,
    pub name: String,
    pub is_child: bool,
    pub hidden: bool,
    pub mat: Mat4,
    pub abs_mat: Mat4,
    pub mesh: Option<usize>,
    pub children: Vec<usize>,
    pub camera: Option<usize>,
    /// v5: node.order (from data.nodeOrders) and needsSort: children render sorted by order
    pub order: f64,
    pub needs_sort: bool,
    /// v5 GltfInstancer: EXT_mesh_gpu_instancing matrices (16 floats each)
    pub instancer: Option<Rc<Vec<f32>>>,
    translation: Option<[f32; 3]>,
    rotation: Option<[f32; 4]>,
    scale: Option<[f32; 3]>,
}

pub struct MeshGroup {
    pub name: String,
    pub prims: Vec<Prim>,
    pub bounds: BBox,
}

/// gltfMesh: one primitive
pub struct Prim {
    pub geom: Rc<Geometry>,
    /// geom.vertexColors (COLOR_0), itemSize 4
    pub vertex_colors: Option<Vec<f32>>,
    /// glTF primitive mode (4 = TRIANGLES)
    pub primitive: u32,
    pub material: Option<usize>,
    pub bounds: BBox,
    mesh: Option<Mesh>,
    /// mesh._gltfInstancer: the node whose instances the mesh holds
    inst_key: Option<usize>,
    /// geom.morphTargets as GltfTargetsRenderer lays them out in its float texture
    morph: Option<Box<Morph>>,
    /// gltfMesh.weights: the node's animated weights, kept from the last render that had them
    weights: Option<Vec<f64>>,
    /// JOINTS_0 / WEIGHTS_0 as geometry attributes attrJoints / attrWeights (raw values, 4 per vertex)
    joints: Option<Vec<f32>>,
    skin_weights: Option<Vec<f32>>,
    /// _matDiffuseColor (baseColorFactor), _matPbrMetalness, _matPbrRoughness (null: None)
    pub mat_diffuse: Option<[f32; 4]>,
    pub mat_metal: Option<f32>,
    pub mat_rough: Option<f32>,
    /// _matDiffuseColorOrig etc.: the shader's values before the last override (undefined: None)
    orig_diffuse: Option<[f32; 4]>,
    orig_metal: Option<f32>,
    orig_rough: Option<f32>,
}

pub struct Gltf {
    pub json: Rc<json::Root>,
    pub nodes: Vec<Node>,
    pub meshes: Vec<MeshGroup>,
    pub bounds: BBox,
    /// outPoints (BoundingPoints)
    pub bounding_points: Vec<f64>,
    /// maxTimeDict in insertion order (animation name -> last key time)
    pub max_time: Vec<(String, f64)>,
    /// Object.keys(uniqueAnimNames)
    pub anim_names: Vec<String>,
    /// gltf.time, set by the scene op every frame
    pub time: f64,
    /// gltf.loaded (Date.now()): a unique id per load
    pub loaded: u64,
    pub version: u32,
    /// KHR_draco_mesh_compression is used: the op shows an error, nothing is parsed
    pub needs_draco: bool,
    /// json.materials as plain JSON (absent properties matter: the typed json fills in defaults)
    pub raw_materials: Vec<serde_json::Value>,
    /// the whole JSON chunk as plain JSON (images, bufferViews for GltfTexture)
    pub raw_json: serde_json::Value,
    /// gltf.chunks[1]: the BIN chunk
    pub bin: Option<Rc<Vec<u8>>>,
    /// gltf.shaders: material index -> shader (GltfSetMaterial)
    pub shaders: std::collections::HashMap<usize, crate::cgl::ShaderId>,
    /// the scene's "Use Material Properties"
    pub use_mat_props: bool,
    // --- v5 ---
    /// GltfScene_v5: materials (GltfMaterial) bind to the shader's materialPropUniforms
    pub v5: bool,
    /// "Use Material Textures", "Set gl states"
    pub use_mat_tex_props: bool,
    pub set_gl_states: bool,
    pub materials: Vec<GltfMaterial>,
    /// gltf.textures by image index: (filter, wrap) to load with, filled in by the op (GltfTexture class)
    pub texture_requests: Vec<Option<TextureRequest>>,
    pub textures: Vec<Option<Rc<crate::texture::Texture>>>,
    /// whiteTex, neutralNormalTex (CGL.Texture.getColorTexture: 8x8, nearest, the bytes as given)
    pub white_tex: Option<Rc<crate::texture::Texture>>,
    /// GltfInstancer.mod
    inst_mod: Option<crate::shadermod::ShaderModifier>,
    /// json.skins: joint node indices and the inverse bind matrices (accBuffers, 16 per joint)
    skins: Vec<(Vec<usize>, Vec<f32>)>,
    pub normal_tex: Option<Rc<crate::texture::Texture>>,
}

/// new GltfTexture(gltf, idx, texInfo, sampler): how the image is loaded
#[derive(Clone, Copy)]
pub struct TextureRequest {
    pub filter: crate::texture::Filter,
    pub wrap: crate::texture::Wrap,
}

/// GltfScene_v5's GltfMaterial
pub struct GltfMaterial {
    diffuse: [f32; 4],
    metal: f32,
    rough: f32,
    unlit: f32,
    emissive: [f32; 3],
    emissive_strength: f32,
    tex_transform: [f32; 4],
    double_sided: bool,
    alpha_blend: bool,
    /// image indices of _matTexDiffuse, _matTexMetalRough, _matTexOcclusion, _matTexLightmap, _matTexNormal, _matTexEmissive
    tex: [Option<usize>; 6],
    /// whichFace (only with "Set gl states" at construction)
    which_face: u32,
    orig_diffuse: Option<[f32; 4]>,
    orig_metal: Option<f32>,
    orig_rough: Option<f32>,
    orig_emissive: Option<[f32; 3]>,
    orig_emissive_strength: Option<f32>,
    pushed_depth: bool,
    pushed_cull: bool,
    pushed_cull_facing: bool,
}

/// Gltf::parse error for a file without the "glTF" magic
pub const NOT_GLB: &str = "not a glb file";

static LOAD_ID: AtomicU64 = AtomicU64::new(1);
static UNNAMED: AtomicU64 = AtomicU64::new(0);

impl Gltf {
    /// parseGltf + the synchronous part of finishLoading (bounds). Only .glb files: the op
    /// checks for the "glTF" magic and fails otherwise.
    pub fn parse(bytes: &[u8], opts: LoadOptions) -> Result<Gltf, String> {
        if bytes.len() < 4 || &bytes[0..4] != b"glTF" {
            return Err(NOT_GLB.into());
        }
        let glb = gltf::Glb::from_slice(bytes).map_err(|e| e.to_string())?;
        let root: json::Root = json::deserialize::from_slice(&glb.json).map_err(|e| e.to_string())?;
        let mut g = Gltf {
            json: Rc::new(root),
            nodes: vec![],
            meshes: vec![],
            bounds: BBox::default(),
            bounding_points: vec![],
            max_time: vec![],
            anim_names: vec![],
            time: 0.0,
            loaded: LOAD_ID.fetch_add(1, Ordering::Relaxed),
            version: glb.header.version,
            needs_draco: false,
            raw_materials: vec![],
            raw_json: serde_json::Value::Null,
            bin: glb.bin.as_ref().map(|b| Rc::new(b.to_vec())),
            shaders: Default::default(),
            use_mat_props: false,
            v5: opts.v5,
            use_mat_tex_props: true,
            set_gl_states: opts.set_gl_states,
            materials: vec![],
            texture_requests: vec![],
            textures: vec![],
            white_tex: None,
            inst_mod: None,
            skins: vec![],
            normal_tex: None,
        };
        if let Ok(raw) = serde_json::from_slice::<serde_json::Value>(&glb.json) {
            if let Some(serde_json::Value::Array(m)) = raw.get("materials") {
                g.raw_materials = m.clone();
            }
            g.raw_json = raw;
        }
        let root = g.json.clone();
        if root.extensions_used.iter().any(|e| e == "KHR_draco_mesh_compression") {
            g.needs_draco = true;
            return Ok(g);
        }
        let bin: &[u8] = glb.bin.as_deref().unwrap_or(&[]);
        let acc = read_accessors(&root, bin)?;
        if opts.v5 {
            // materials (and the textures they use) before the meshes, as parseGltf does
            let raw = g.raw_json.clone();
            if let Some(mats) = raw.get("materials").and_then(|m| m.as_array()) {
                for m in mats {
                    let mat = GltfMaterial::new(&mut g, &raw, m, opts.set_gl_states);
                    g.materials.push(mat);
                }
            }
        }

        // meshes (gltfMeshGroup), "unnamed mesh N" counts per load
        let mut unknown = 0;
        for m in &root.meshes {
            let name = m.name.clone().unwrap_or_else(|| {
                unknown += 1;
                format!("unnamed mesh {}", unknown - 1)
            });
            let mut group = MeshGroup { name, prims: vec![], bounds: BBox::default() };
            for p in &m.primitives {
                let mut prim = build_prim(p, &acc, opts);
                prim.material_props(&g.raw_materials);
                group.bounds.apply_bbox(&prim.bounds);
                group.prims.push(prim);
            }
            g.meshes.push(group);
        }

        // nodes
        let mut is_child = vec![false; root.nodes.len()];
        for n in &root.nodes {
            for c in n.children.iter().flatten() {
                if let Some(f) = is_child.get_mut(c.value()) {
                    *f = true;
                }
            }
        }
        for (i, n) in root.nodes.iter().enumerate() {
            let name = match &n.name {
                Some(s) if !s.is_empty() => s.clone(),
                _ if n.mesh.is_some() => "unnamed".into(),
                _ => format!("unnamed node {}", UNNAMED.fetch_add(1, Ordering::Relaxed)),
            };
            let mut node = Node {
                skin: n.skin.map(|s| s.value()).filter(|&s| s < root.skins.len()),
                skin_mod: None,
                anim_actions: vec![],
                anim_trans: None,
                anim_rot: None,
                anim_scale: None,
                anim_weights: None,
                weights: vec![],
                anim_mat: None,
                name,
                is_child: is_child[i],
                hidden: false,
                mat: glm::identity(),
                abs_mat: glm::identity(),
                mesh: None,
                children: n.children.iter().flatten().map(|c| c.value()).collect(),
                camera: n.camera.map(|c| c.value()),
                order: 0.0,
                needs_sort: true,
                instancer: if opts.v5 { instance_matrices(&g.raw_json, i, &acc).filter(|_| opts.gpu_instancing) } else { None },
                translation: n.translation,
                rotation: n.rotation.map(|r| r.0),
                scale: n.scale,
            };
            node.update_matrix(n.mesh.map(|m| m.value()), g.meshes.len());
            g.nodes.push(node);
        }

        for s in &root.skins {
            let inv = s.inverse_bind_matrices.and_then(|i| acc.get(i.value())).map(|a| a.floats()).unwrap_or_default();
            g.skins.push((s.joints.iter().map(|j| j.value()).collect(), inv));
        }

        // loadAnims: one Anim per component and channel, set on the node (setAnim); the lengths (maxTimeDict)
        for an in &root.animations {
            let name = an.name.clone().filter(|n| !n.is_empty()).unwrap_or_else(|| "unknown".into());
            for ch in &an.channels {
                let Some(s) = an.samplers.get(ch.sampler.value()) else { continue };
                let (Some(input), Some(output)) = (acc.get(s.input.value()), acc.get(s.output.value())) else { continue };
                let input = input.floats();
                let output = output.floats();
                let out_type = root.accessors.get(s.output.value()).map(|a| num_comps(&a.type_)).unwrap_or(1);
                let is_scalar = root.accessors.get(s.output.value()).is_some_and(|a| matches!(a.type_, json::validation::Checked::Valid(json::accessor::Type::Scalar)));
                // SCALAR (morph weights): numComps = bufferOut.length / bufferIn.length
                let nc = if is_scalar { if input.is_empty() { 0 } else { output.len() / input.len() } } else { out_type };
                let ease = match s.interpolation {
                    json::validation::Checked::Valid(json::animation::Interpolation::Step) => crate::anim::easing::ABSOLUTE,
                    json::validation::Checked::Valid(json::animation::Interpolation::CubicSpline) => crate::anim::easing::CUBICSPLINE,
                    _ => crate::anim::easing::LINEAR,
                };
                let mut anims: Vec<crate::anim::Anim> = (0..nc).map(|_| crate::anim::Anim::default()).collect();
                let out = |i: usize| output.get(i).map_or(f64::NAN, |&v| v as f64);
                // no key at time 0: the first value (index k, also for cubic splines) at 0
                if input.first().is_some_and(|&t| t != 0.0) {
                    for (k, a) in anims.iter_mut().enumerate() {
                        a.push_key(0.0, out(k), ease);
                    }
                }
                for (j, &t) in input.iter().enumerate() {
                    for (k, a) in anims.iter_mut().enumerate() {
                        // cubic spline: [inTangent, value, outTangent]; the tangents are not used by the easing
                        let v = if ease == crate::anim::easing::CUBICSPLINE { out(j * nc * 3 + k + nc) } else { out(j * nc + k) };
                        a.push_key(t as f64, v, ease);
                    }
                }
                let path = match ch.target.path {
                    json::validation::Checked::Valid(json::animation::Property::Translation) => Some(AnimPath::Translation),
                    json::validation::Checked::Valid(json::animation::Property::Rotation) => Some(AnimPath::Rotation),
                    json::validation::Checked::Valid(json::animation::Property::Scale) => Some(AnimPath::Scale),
                    json::validation::Checked::Valid(json::animation::Property::MorphTargetWeights) => Some(AnimPath::Weights),
                    _ => None,
                };
                if let (Some(node), Some(path)) = (g.nodes.get_mut(ch.target.node.value()), path) {
                    node.set_anim(path, &name, AnimTrack { anims, easing: ease });
                }
                if let Some(&last) = input.last() {
                    match g.max_time.iter_mut().find(|(n, _)| *n == name) {
                        Some(e) => e.1 = last as f64,
                        None => g.max_time.push((name.clone(), last as f64)),
                    }
                }
                if !g.anim_names.contains(&name) {
                    g.anim_names.push(name.clone());
                }
            }
        }

        // finishLoading: bounds over the root nodes
        let mut bounds = BBox::default();
        let mut points = vec![];
        for i in 0..g.nodes.len() {
            if !g.nodes[i].is_child {
                g.calc_bounds(i, None, &mut bounds, &mut points);
            }
        }
        g.bounds = bounds;
        g.bounding_points = points;
        Ok(g)
    }

    /// gltf.getNodes(name)
    pub fn find_nodes(&self, name: &str) -> Vec<usize> {
        (0..self.nodes.len()).filter(|&i| self.nodes[i].name == name).collect()
    }

    fn calc_bounds(&self, i: usize, mat: Option<&Mat4>, bounds: &mut BBox, points: &mut Vec<f64>) {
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

    /// node.unHide() for all nodes
    pub fn unhide_all(&mut self) {
        for n in &mut self.nodes {
            n.hidden = false;
        }
    }

    /// node.transform(cgl): applies the node matrix, or the animated one at gltf.time, and remembers
    /// the absolute one
    pub fn transform(&mut self, cgl: &mut Cgl, i: usize) {
        let t = self.time;
        self.transform_at(cgl, i, t);
    }

    /// node.transform(cgl, _time)
    pub fn transform_at(&mut self, cgl: &mut Cgl, i: usize, time: f64) {
        let n = &mut self.nodes[i];
        if n.anim_trans.is_none() && n.anim_rot.is_none() && n.anim_scale.is_none() {
            cgl.transform_model(&n.mat);
            n.anim_mat = None;
        } else {
            let mut m = glm::identity();
            if let Some(tr) = n.anim_trans.as_mut() {
                let v = [0, 1, 2].map(|k| tr.anims.get_mut(k).map_or(f64::NAN, |a| a.value_at(time)) as f32);
                m = glm::translate(&m, v);
            } else if let Some(t) = n.translation {
                m = glm::translate(&m, t);
            }
            if let Some(rt) = n.anim_rot.as_mut() {
                let q = if rt.easing == crate::anim::easing::ABSOLUTE {
                    [0, 1, 2, 3].map(|k| rt.anims.get_mut(k).map_or(f64::NAN, |a| a.value_at(time)) as f32)
                } else {
                    slerp_quaternion(time, &mut rt.anims)
                };
                m = glm::multiply(&m, &from_quat(q));
            } else if let Some(r) = n.rotation {
                m = glm::multiply(&m, &from_quat(r));
            }
            if let Some(sc) = n.anim_scale.as_mut() {
                let v = [0, 1, 2].map(|k| sc.anims.get_mut(k).map_or(f64::NAN, |a| a.value_at(time)) as f32);
                m = glm::scale(&m, v);
            } else if let Some(s) = n.scale {
                m = glm::scale(&m, s);
            }
            cgl.transform_model(&m);
            n.anim_mat = Some(m);
        }
        if let Some(w) = n.anim_weights.as_mut() {
            n.weights.resize(w.anims.len(), 0.0);
            for (k, a) in w.anims.iter_mut().enumerate() {
                n.weights[k] = a.value_at(time);
            }
        }
        n.abs_mat = cgl.m_matrix;
    }

    /// setAnimAction(name) on every node (updateAnimation)
    pub fn set_anim_action(&mut self, name: &str) {
        for n in &mut self.nodes {
            n.set_anim_action(name);
        }
    }

    /// node.render(cgl, dontTransform, dontDrawMesh, ignoreMaterial, ignoreChilds, drawHidden)
    #[allow(clippy::too_many_arguments)]
    pub fn render_node(&mut self, cgl: &mut Cgl, i: usize, dont_transform: bool, dont_draw_mesh: bool, ignore_material: bool, ignore_childs: bool, draw_hidden: bool) {
        if !dont_transform {
            cgl.push_model_matrix();
        }
        // "if (!dontTransform || this.skinRenderer) this.transform(cgl, _time)"
        if !dont_transform || self.nodes[i].skin.is_some() {
            self.transform(cgl, i);
        }
        if self.v5 && self.nodes[i].needs_sort {
            // children.sort((a, b) => nodes[a].order - nodes[b].order) (stable)
            let mut ch = std::mem::take(&mut self.nodes[i].children);
            ch.sort_by(|&a, &b| {
                let o = |k: usize| self.nodes.get(k).map_or(f64::NAN, |n| n.order);
                (o(a) - o(b)).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
            });
            self.nodes[i].children = ch;
            self.nodes[i].needs_sort = false;
        }
        let hidden = self.nodes[i].hidden;
        if !hidden || draw_hidden {
            if let (Some(m), false) = (self.nodes[i].mesh, dont_draw_mesh) {
                // node.weights exist once animWeights played
                let weights = self.nodes[i].anim_weights.as_ref().map(|_| self.nodes[i].weights.clone());
                let skin = self.nodes[i].skin.map(|_| i);
                if self.v5 {
                    let inst = self.nodes[i].instancer.clone().map(|v| (i, v));
                    self.render_mesh_group_v5(cgl, m, ignore_material, inst, weights, skin);
                } else {
                    self.render_mesh_group(cgl, m, ignore_material, weights, skin);
                }
            }
        }
        if !ignore_childs && !hidden {
            for k in 0..self.nodes[i].children.len() {
                let c = self.nodes[i].children[k];
                if c < self.nodes.len() {
                    self.render_node(cgl, c, dont_transform, dont_draw_mesh, ignore_material, ignore_childs, draw_hidden);
                }
            }
        }
        if !dont_transform {
            cgl.pop_model_matrix();
        }
    }

    /// gltfMesh.render (v5): the material's shader from gltf.shaders, or with "Use Material Properties"
    /// the GltfMaterial bound to the current shader's materialPropUniforms around the draw
    fn render_mesh_group_v5(&mut self, cgl: &mut Cgl, m: usize, ignore_material: bool, inst: Option<(usize, Rc<Vec<f32>>)>, weights: Option<Vec<f64>>, skin: Option<usize>) {
        for k in 0..self.meshes[m].prims.len() {
            let p = &mut self.meshes[m].prims[k];
            if p.mesh.is_none() {
                p.mesh = Some(p.create_mesh(cgl));
            }
            let mat = p.material;
            let assigned = mat.and_then(|i| self.shaders.get(&i).copied());
            let use_mat = !ignore_material && assigned.is_some();
            if let (true, Some(s)) = (use_mat, assigned) {
                cgl.push_shader(s);
            }
            if let Some(n) = skin {
                self.skin_start(cgl, n);
            }
            // GltfInstancer.renderStart / reset: the instance matrices go onto the mesh when another
            // instancer (or none) used it last; the "gltfinstancer" module multiplies mMatrix by instMat
            let p = &mut self.meshes[m].prims[k];
            let key = inst.as_ref().map(|(n, _)| *n);
            if p.inst_key != key {
                if let Some(mesh) = p.mesh.as_mut() {
                    match &inst {
                        Some((_, mats)) => {
                            mesh.set_instanced(&cgl.gl, crate::cgl::attribute_slot("instMat").unwrap(), mats, 16);
                            set_num_instances(cgl, mesh, (mats.len() / 16) as i32);
                            p.inst_key = key;
                        }
                        // reset() only acts on a mesh an instancer used
                        None if p.inst_key.is_some() => {
                            set_num_instances(cgl, mesh, 0);
                            p.inst_key = None;
                        }
                        None => {}
                    }
                }
            }
            if let Some(w) = &weights {
                self.meshes[m].prims[k].weights = Some(w.clone());
            }
            let morphed = self.meshes[m].prims[k].morph_start(cgl, true);
            if inst.is_some() {
                let md = self.inst_mod.get_or_insert_with(|| {
                    let mut md = crate::shadermod::ShaderModifier::new();
                    md.add_module(crate::shadermod::ModuleDef {
                        title: "gltfinstancer".into(),
                        name: "MODULE_VERTEX_POSITION",
                        priority: -2,
                        src_head_vert: "IN mat4 instMat;\n".into(),
                        src_body_vert: "mMatrix*=instMat;\n".into(),
                        ..Default::default()
                    });
                    md
                });
                md.bind(cgl);
            }
            let bind = self.use_mat_props && assigned.is_none() && mat.is_some_and(|i| i < self.materials.len());
            let cur = cgl.current_shader();
            if bind {
                self.bind_material(cgl, mat.unwrap(), cur);
            }
            if let Some(mesh) = &self.meshes[m].prims[k].mesh {
                cgl.draw(mesh);
            }
            if bind {
                self.unbind_material(cgl, mat.unwrap(), cur);
            }
            if inst.is_some() {
                if let Some(md) = self.inst_mod.as_mut() {
                    md.unbind(cgl);
                }
            }
            if morphed {
                self.meshes[m].prims[k].morph_finish(cgl);
            }
            if let Some(n) = skin {
                self.skin_finish(cgl, n);
            }
            if use_mat {
                cgl.pop_shader();
            }
        }
    }

    /// GltfSkin.renderStart: bone matrices (joint node's last absolute matrix * inverse bind matrix) on
    /// the node's "skin" module, identity model matrix while the mesh draws
    fn skin_start(&mut self, cgl: &mut Cgl, n: usize) {
        let Some(si) = self.nodes[n].skin else { return };
        let (joints, inv) = &self.skins[si];
        let mut mats = vec![0.0f32; joints.len() * 16];
        for (i, &j) in joints.iter().enumerate() {
            let ib: Mat4 = std::array::from_fn(|k| inv.get(i * 16 + k).copied().unwrap_or(f32::NAN));
            let abs = self.nodes.get(j).map_or(glm::identity(), |nd| nd.abs_mat);
            mats[i * 16..i * 16 + 16].copy_from_slice(&glm::multiply(&abs, &ib));
        }
        let num = joints.len();
        let md = self.nodes[n].skin_mod.get_or_insert_with(|| {
            let mut m = crate::shadermod::ShaderModifier::new();
            m.add_module(crate::shadermod::ModuleDef {
                title: "skin".into(),
                name: "MODULE_VERTEX_POSITION",
                priority: -2,
                src_head_vert: include_str!("../shaders/ops/Ops.Gl.GLTF.GltfScene_v4/att_skin_head.vert").into(),
                src_body_vert: include_str!("../shaders/ops/Ops.Gl.GLTF.GltfScene_v4/att_skin.vert").into(),
                ..Default::default()
            });
            m.add_uniform(crate::cgl::Stage::Undeclared, "MOD_boneMats", UniformValue::M4Arr(vec![]));
            m
        });
        // set before bind: the first draw with a material (frame 1) gets the empty array, collapsing the mesh
        md.set_uniform_copies(cgl, "MOD_boneMats", UniformValue::M4Arr(mats));
        md.define("SKIN_NUM_BONES", &num.to_string());
        md.bind(cgl);
        cgl.push_model_matrix();
        cgl.m_matrix = glm::identity();
    }

    /// GltfSkin.renderFinish
    fn skin_finish(&mut self, cgl: &mut Cgl, n: usize) {
        cgl.pop_model_matrix();
        if let Some(md) = self.nodes[n].skin_mod.as_mut() {
            md.unbind(cgl);
        }
    }

    fn white(&mut self, cgl: &Cgl) -> Rc<crate::texture::Texture> {
        self.white_tex.get_or_insert_with(|| color_texture(cgl, [255, 255, 255, 1])).clone()
    }
    fn neutral_normal(&mut self, cgl: &Cgl) -> Rc<crate::texture::Texture> {
        self.normal_tex.get_or_insert_with(|| color_texture(cgl, [128, 128, 255, 1])).clone()
    }
    fn mat_tex(&mut self, cgl: &mut Cgl, img: Option<usize>, fallback_normal: bool) -> Rc<crate::texture::Texture> {
        if let Some(t) = img.and_then(|i| self.textures.get(i).cloned().flatten()) {
            return t;
        }
        if img.is_some() {
            // a GltfTexture whose image did not load keeps its empty texture
            return cgl.empty_texture();
        }
        if fallback_normal { self.neutral_normal(cgl) } else { self.white(cgl) }
    }

    /// GltfMaterial.bind(cgl, currentShader)
    fn bind_material(&mut self, cgl: &mut Cgl, mi: usize, cur: crate::cgl::ShaderId) {
        let Some(mp) = cgl.shaders[cur].mat_props.clone() else { return };
        let (use_tex, gl_states) = (self.use_mat_tex_props, self.set_gl_states);
        {
            let s = &mut cgl.shaders[cur];
            let m = &mut self.materials[mi];
            if let Some(u) = mp.emissive_color {
                if let Some(UniformValue::F3(v)) = s.uniform_value(u) {
                    m.orig_emissive = Some(*v);
                }
                s.set_uniform(u, UniformValue::F3(m.emissive));
            }
            if let Some(u) = mp.emissive_strength {
                if let Some(UniformValue::F1(v)) = s.uniform_value(u) {
                    m.orig_emissive_strength = Some(*v);
                }
                s.set_uniform(u, UniformValue::F1(m.emissive_strength));
            }
            if let Some(u) = mp.unlit {
                s.set_uniform(u, UniformValue::F1(m.unlit));
            }
            if let Some(u) = mp.diffuse_color {
                if let Some(UniformValue::F4(v)) = s.uniform_value(u) {
                    m.orig_diffuse = Some(*v);
                }
                s.set_uniform(u, UniformValue::F4(m.diffuse));
            }
            let mr_valid = mp.metal_roughness_texture.is_some_and(|u| s.uniform_valid_loc(u));
            if !mr_valid {
                if let Some(u) = mp.pbr_metalness {
                    if let Some(UniformValue::F1(v)) = s.uniform_value(u) {
                        m.orig_metal = Some(*v);
                    }
                    s.set_uniform(u, UniformValue::F1(m.metal));
                }
                if let Some(u) = mp.pbr_roughness {
                    if let Some(UniformValue::F1(v)) = s.uniform_value(u) {
                        m.orig_rough = Some(*v);
                    }
                    s.set_uniform(u, UniformValue::F1(m.rough));
                }
            }
        }
        if !use_tex {
            return;
        }
        let (blend, double_sided, which_face) = {
            let m = &self.materials[mi];
            (m.alpha_blend, m.double_sided, m.which_face)
        };
        cgl.push_depth_test(true);
        cgl.push_depth_write(!(gl_states && blend));
        self.materials[mi].pushed_depth = true;
        if gl_states {
            cgl.push_cull_face(!double_sided);
            self.materials[mi].pushed_cull = true;
            if which_face != 0 {
                cgl.push_cull_face_facing(which_face);
                self.materials[mi].pushed_cull_facing = true;
            }
        }
        let tex = self.materials[mi].tex;
        let valid = |cgl: &Cgl, u: Option<&'static str>| u.filter(|u| cgl.shaders[cur].uniform_valid_loc(u));
        if let Some(u) = mp.tex_transform {
            let t = self.materials[mi].tex_transform;
            cgl.shaders[cur].set_uniform(u, UniformValue::F4(t));
        }
        if let Some(u) = valid(cgl, mp.diffuse_texture) {
            let t = self.mat_tex(cgl, tex[0], false);
            cgl.shaders[cur].set_uniform_texture(u, t);
        }
        if let Some(u) = valid(cgl, mp.metal_roughness_texture) {
            let (rough, metal) = (self.materials[mi].rough, self.materials[mi].metal);
            let has = tex[1].is_some();
            let t = self.mat_tex(cgl, tex[1], false);
            let s = &mut cgl.shaders[cur];
            for (pu, v) in [(mp.pbr_roughness, if has { 1.0 } else { rough }), (mp.pbr_metalness, if has { 1.0 } else { metal })] {
                if let Some(pu) = pu {
                    s.set_uniform(pu, UniformValue::F1(v));
                }
            }
            s.set_uniform_texture(u, t);
        }
        if let Some(u) = valid(cgl, mp.occlusion_texture) {
            let t = self.mat_tex(cgl, tex[2], false);
            cgl.shaders[cur].set_uniform_texture(u, t);
        }
        if let Some(u) = valid(cgl, mp.lightmap_texture) {
            let t = self.mat_tex(cgl, tex[3], false);
            cgl.shaders[cur].set_uniform_texture(u, t);
        }
        if mp.emissive_color.is_some() {
            if let Some(u) = valid(cgl, mp.emission_texture) {
                let t = self.mat_tex(cgl, tex[5], false);
                cgl.shaders[cur].set_uniform_texture(u, t);
            }
        }
        if let Some(u) = valid(cgl, mp.normal_texture) {
            let t = self.mat_tex(cgl, tex[4], true);
            cgl.shaders[cur].set_uniform_texture(u, t);
        }
    }

    /// GltfMaterial.unbind(cgl, currentShader): restores through the v4 uniforms (uniformColorDiffuse ..)
    fn unbind_material(&mut self, cgl: &mut Cgl, mi: usize, cur: crate::cgl::ShaderId) {
        if self.materials[mi].pushed_depth {
            cgl.pop_depth_test();
            cgl.pop_depth_write();
            self.materials[mi].pushed_depth = false;
        }
        let [diff_u, metal_u, rough_u] = cgl.shaders[cur].gltf_props;
        {
            let m = &self.materials[mi];
            let s = &mut cgl.shaders[cur];
            if let (Some(u), Some(o)) = (diff_u, m.orig_diffuse) {
                s.set_uniform(u, UniformValue::F4(o));
            }
            if let (Some(u), Some(o)) = (metal_u, m.orig_metal) {
                s.set_uniform(u, UniformValue::F1(o));
            }
            if let (Some(u), Some(o)) = (rough_u, m.orig_rough) {
                s.set_uniform(u, UniformValue::F1(o));
            }
        }
        // currentShader.materialPropUniforms.emissiveColor throws without materialPropUniforms
        if let Some(mp) = cgl.shaders[cur].mat_props.clone() {
            let (oe, oes) = (self.materials[mi].orig_emissive, self.materials[mi].orig_emissive_strength);
            let s = &mut cgl.shaders[cur];
            if let (Some(u), Some(o)) = (mp.emissive_color, oe) {
                s.set_uniform(u, UniformValue::F3(o));
            }
            if let (Some(u), Some(o)) = (mp.emissive_strength, oes) {
                s.set_uniform(u, UniformValue::F1(o));
            }
            if let Some(u) = mp.normal_texture {
                let t = self.neutral_normal(cgl);
                cgl.shaders[cur].set_uniform_texture(u, t);
            }
            for u in [mp.occlusion_texture, mp.diffuse_texture, mp.metal_roughness_texture].into_iter().flatten() {
                let t = self.white(cgl);
                cgl.shaders[cur].set_uniform_texture(u, t);
            }
        }
        let m = &mut self.materials[mi];
        if m.pushed_cull {
            cgl.pop_cull_face();
            m.pushed_cull = false;
        }
        if m.pushed_cull_facing {
            cgl.pop_cull_face_facing();
            m.pushed_cull_facing = false;
        }
    }

    /// gltfMeshGroup.render -> gltfMesh.render (v4): the material's shader from gltf.shaders, or with
    /// "Use Material Properties" the glTF colour/metalness/roughness on the current shader's uniforms
    fn render_mesh_group(&mut self, cgl: &mut Cgl, m: usize, ignore_material: bool, weights: Option<Vec<f64>>, skin: Option<usize>) {
        if self.v5 {
            return self.render_mesh_group_v5(cgl, m, ignore_material, None, weights, skin);
        }
        let use_props = self.use_mat_props;
        for k in 0..self.meshes[m].prims.len() {
            let p = &mut self.meshes[m].prims[k];
            if p.mesh.is_none() {
                p.mesh = Some(p.create_mesh(cgl));
            }
            let assigned = p.material.and_then(|i| self.shaders.get(&i).copied());
            let use_mat = !ignore_material && assigned.is_some();
            if let (true, Some(s)) = (use_mat, assigned) {
                cgl.push_shader(s);
            }
            // meshGroup: skinRenderer.renderStart after the material shader, before gltfMesh.render
            if let Some(n) = skin {
                self.skin_start(cgl, n);
            }
            let p = &mut self.meshes[m].prims[k];
            let cur = cgl.current_shader();
            let [diff_u, metal_u, rough_u] = cgl.shaders[cur].gltf_props;
            if assigned.is_none() && use_props {
                let s = &mut cgl.shaders[cur];
                if let (Some(u), Some(d)) = (diff_u, p.mat_diffuse) {
                    if let Some(UniformValue::F4(v)) = s.uniform_value(u) {
                        p.orig_diffuse = Some(*v);
                    }
                    s.set_uniform(u, UniformValue::F4(d));
                }
                if let Some(u) = metal_u {
                    match p.mat_metal {
                        Some(v) => {
                            if let Some(UniformValue::F1(o)) = s.uniform_value(u) {
                                p.orig_metal = Some(*o);
                            }
                            s.set_uniform(u, UniformValue::F1(v));
                        }
                        None => s.set_uniform(u, UniformValue::F1(0.0)),
                    }
                }
                if let Some(u) = rough_u {
                    match p.mat_rough {
                        Some(v) => {
                            if let Some(UniformValue::F1(o)) = s.uniform_value(u) {
                                p.orig_rough = Some(*o);
                            }
                            s.set_uniform(u, UniformValue::F1(v));
                        }
                        None => s.set_uniform(u, UniformValue::F1(0.0)),
                    }
                }
            }
            if let Some(w) = &weights {
                p.weights = Some(w.clone());
            }
            let morphed = p.morph_start(cgl, false);
            if let Some(mesh) = &p.mesh {
                cgl.draw(mesh);
            }
            if morphed {
                p.morph_finish(cgl);
            }
            if use_props {
                // setMatProps: restore (an undefined original leaves the uniform as it is)
                let s = &mut cgl.shaders[cur];
                if let (Some(u), Some(_), Some(o)) = (diff_u, p.mat_diffuse, p.orig_diffuse) {
                    s.set_uniform(u, UniformValue::F4(o));
                }
                if let (Some(u), Some(o)) = (metal_u, p.orig_metal) {
                    s.set_uniform(u, UniformValue::F1(o));
                }
                if let (Some(u), Some(o)) = (rough_u, p.orig_rough) {
                    s.set_uniform(u, UniformValue::F1(o));
                }
            }
            if let Some(n) = skin {
                self.skin_finish(cgl, n);
            }
            if use_mat {
                cgl.pop_shader();
            }
        }
    }

    pub fn dispose(&mut self, cgl: &Cgl) {
        for g in &mut self.meshes {
            for p in &mut g.prims {
                if let Some(mut m) = p.mesh.take() {
                    m.dispose(&cgl.gl);
                }
            }
        }
    }
}

/// GltfTargetsRenderer's texture data: per target a row (or rows_per_geom rows) of positions, normals,
/// tangents (as present), float RGBA
pub struct Morph {
    pixels: Option<Vec<f32>>,
    w: usize,
    h: usize,
    rows_per_target: usize,
    rows_per_geom: usize,
    tex: Option<Rc<crate::texture::Texture>>,
    modifier: Option<crate::shadermod::ShaderModifier>,
}

/// geom.morphTargets (fillGeomAttribs per target; a target without positions is a copy of the raw
/// geometry with zeroed vertices) and makeTex (v4 / v5 layouts). None without targets, or when v5's
/// texture would be taller than 2048.
fn morph_data(p: &json::mesh::Primitive, acc: &[AccBuf], v5: bool) -> Option<Box<Morph>> {
    use json::mesh::Semantic as S;
    use json::validation::Checked;
    let targets = p.targets.as_ref().filter(|t| !t.is_empty())?;
    let get = |i: Option<json::Index<json::Accessor>>| i.and_then(|i| acc.get(i.value())).map(|a| a.floats()).unwrap_or_default();
    let main = |s: S| p.attributes.get(&Checked::Valid(s)).and_then(|i| acc.get(i.value())).map(|a| a.floats()).unwrap_or_default();
    let geoms: Vec<[Vec<f32>; 3]> = targets
        .iter()
        .map(|t| {
            let v = get(t.positions);
            if v.len() > 1 {
                [v, get(t.normals), get(t.tangents)]
            } else {
                [vec![0.0; main(S::Positions).len()], main(S::Normals), main(S::Tangents)]
            }
        })
        .collect();
    let mut w = geoms[0][0].len() / 3;
    let mut rows_per_geom = 1;
    let max = 2048;
    if v5 && w > max {
        rows_per_geom = w.div_ceil(max);
        w = max;
    }
    if !v5 {
        w = w.min(16383); // MAX_TEXTURE_SIZE - 1
    }
    let rows_per_target = geoms[0].iter().filter(|a| !a.is_empty()).count();
    let h = geoms.len() * rows_per_target * rows_per_geom;
    if v5 && h > max {
        return None;
    }
    let mut px = vec![0.0f32; w * h * 4];
    let mut row = 0;
    for g in &geoms {
        for a in g.iter().filter(|a| !a.is_empty()) {
            for j in (0..a.len()).step_by(3) {
                let base = (row * w + j / 3) * 4;
                for k in 0..3 {
                    if let Some(x) = px.get_mut(base + k) {
                        *x = a.get(j + k).copied().unwrap_or(f32::NAN);
                    }
                }
                if let Some(x) = px.get_mut(base + 3) {
                    *x = 1.0;
                }
            }
            row += rows_per_geom;
        }
    }
    Some(Box::new(Morph { pixels: Some(px), w, h, rows_per_target, rows_per_geom, tex: None, modifier: None }))
}

/// mesh.setNumInstances(n): instanceIndex 0..n when the count changes
fn set_num_instances(cgl: &mut Cgl, mesh: &mut Mesh, n: i32) {
    if mesh.instances != n {
        mesh.instances = n;
        let idx: Vec<f32> = (0..n).map(|i| i as f32).collect();
        mesh.set_instanced(&cgl.gl, crate::cgl::attribute_slot("instanceIndex").unwrap(), &idx, 1);
    }
    cgl.state.vao = 0;
}

/// gltfNode's EXT_mesh_gpu_instancing: a matrix per instance from TRANSLATION / ROTATION / SCALE
/// (raw accessor values; the count of the first attribute). None without instances.
fn instance_matrices(raw: &serde_json::Value, node: usize, acc: &[AccBuf]) -> Option<Rc<Vec<f32>>> {
    let attr = raw.get("nodes")?.get(node)?.get("extensions")?.get("EXT_mesh_gpu_instancing")?.get("attributes")?.as_object()?;
    let get = |k: &str| attr.get(k).and_then(|v| v.as_u64()).and_then(|i| acc.get(i as usize)).map(|a| a.floats());
    let (t, r, s) = (get("TRANSLATION"), get("ROTATION"), get("SCALE"));
    let first = attr.values().next()?.as_u64()? as usize;
    let num = raw.get("accessors")?.get(first)?.get("count")?.as_u64()? as usize;
    if num == 0 {
        return None;
    }
    let at = |v: &Option<Vec<f32>>, i: usize, d: f32| v.as_ref().map_or(d, |v| v.get(i).copied().unwrap_or(f32::NAN));
    let mut out = Vec::with_capacity(num * 16);
    for i in 0..num {
        let tr = [at(&t, i * 3, 0.0), at(&t, i * 3 + 1, 0.0), at(&t, i * 3 + 2, 0.0)];
        // quat.normalize (from_quat expects a unit quaternion)
        let mut q = if r.is_some() { [at(&r, i * 4, 0.0), at(&r, i * 4 + 1, 0.0), at(&r, i * 4 + 2, 0.0), at(&r, i * 4 + 3, 1.0)] } else { [0.0, 0.0, 0.0, 1.0] };
        let len = q.iter().map(|v| v * v).sum::<f32>();
        if len > 0.0 {
            q = q.map(|v| v / len.sqrt());
        }
        let sc = [at(&s, i * 3, 1.0), at(&s, i * 3 + 1, 1.0), at(&s, i * 3 + 2, 1.0)];
        // mat4.fromRotationTranslationScale = T * R * S
        let m = glm::scale(&glm::multiply(&glm::translate(&glm::identity(), tr), &from_quat(q)), sc);
        out.extend_from_slice(&m);
    }
    Some(Rc::new(out))
}

/// CGL.Texture.getColorTexture(cgl, r, g, b, a): 8x8 of the given bytes (alpha always 255), nearest, clamp (initFromData
/// with FILTER_NEAREST forces nearest + clamp)
fn color_texture(cgl: &Cgl, c: [u8; 4]) -> Rc<crate::texture::Texture> {
    use crate::texture::{Filter, PixelFormat, Texture, Wrap};
    let data: Vec<u8> = (0..64).flat_map(|_| [c[0], c[1], c[2], 255]).collect();
    Texture::new(&cgl.gl, 8, 8, Filter::Nearest, Wrap::ClampToEdge, PixelFormat::Rgba8, Some(&data))
}

impl GltfMaterial {
    /// new GltfMaterial(gltf, json): factors, and the images of its textures (gltf.textures[source] is
    /// created by the first material using it, with the sampler of a baseColorTexture)
    fn new(g: &mut Gltf, raw: &serde_json::Value, j: &serde_json::Value, set_gl_states: bool) -> GltfMaterial {
        use crate::texture::{Filter, Wrap};
        let f = |v: Option<&serde_json::Value>| v.and_then(|x| x.as_f64()).map(|x| x as f32);
        let mut m = GltfMaterial {
            diffuse: [1.0; 4],
            metal: 0.0,
            rough: 1.0,
            unlit: 0.0,
            emissive: [0.0; 3],
            emissive_strength: 1.0,
            tex_transform: [1.0, 1.0, 0.0, 0.0],
            double_sided: j.get("doubleSided").and_then(|v| v.as_bool()).unwrap_or(false),
            alpha_blend: j.get("alphaMode").and_then(|v| v.as_str()) == Some("BLEND"),
            tex: [None; 6],
            which_face: 0,
            orig_diffuse: None,
            orig_metal: None,
            orig_rough: None,
            orig_emissive: None,
            orig_emissive_strength: None,
            pushed_depth: false,
            pushed_cull: false,
            pushed_cull_facing: false,
        };
        let ext = j.get("extensions");
        if ext.and_then(|e| e.get("KHR_materials_unlit")).is_some() {
            m.unlit = 1.0;
        }
        if let Some(e) = j.get("emissiveFactor").and_then(|v| v.as_array()) {
            let c = |i: usize| e.get(i).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
            m.emissive = [c(0), c(1), c(2)];
        }
        if let Some(s) = f(ext.and_then(|e| e.get("KHR_materials_emissive_strength")).and_then(|e| e.get("emissiveStrength"))) {
            m.emissive_strength = s;
        }
        let textures = raw.get("textures").and_then(|t| t.as_array()).cloned().unwrap_or_default();
        let samplers = raw.get("samplers").and_then(|t| t.as_array()).cloned().unwrap_or_default();
        let tex_for = |g: &mut Gltf, info: &serde_json::Value, with_sampler: bool| -> Option<usize> {
            let ti = info.get("index")?.as_u64()? as usize;
            let mut t = textures.get(ti)?;
            if let Some(b) = t.get("extensions").and_then(|e| e.get("KHR_texture_basisu")) {
                t = b;
            }
            let src = t.get("source")?.as_u64()? as usize;
            if g.texture_requests.len() <= src {
                g.texture_requests.resize(src + 1, None);
            }
            if g.texture_requests[src].is_none() {
                let (mut filter, mut wrap) = (Filter::Mipmap, Wrap::Repeat);
                let sampler = if with_sampler { t.get("sampler").and_then(|s| s.as_u64()).and_then(|s| samplers.get(s as usize)) } else { None };
                if let Some(s) = sampler {
                    match s.get("minFilter").and_then(|v| v.as_u64()) {
                        Some(9984) | Some(9728) => filter = Filter::Nearest,
                        Some(9729) => filter = Filter::Linear,
                        _ => {}
                    }
                    match s.get("wrapS").and_then(|v| v.as_u64()) {
                        // WRAP_CLAMP is undefined in CGL: the texture keeps GL's default (repeat)
                        Some(33071) | Some(10497) => wrap = Wrap::Repeat,
                        Some(33648) => wrap = Wrap::MirroredRepeat,
                        _ => {}
                    }
                }
                g.texture_requests[src] = Some(TextureRequest { filter, wrap });
            }
            Some(src)
        };
        if let Some(lm) = ext.and_then(|e| e.get("CABLES_materials_lightmap")).and_then(|l| l.get("lightMapTexture")) {
            m.tex[3] = tex_for(g, lm, false);
        }
        if let Some(pbr) = j.get("pbrMetallicRoughness") {
            if let Some(c) = pbr.get("baseColorFactor").and_then(|v| v.as_array()) {
                let c = |i: usize| c.get(i).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
                m.diffuse = [c(0), c(1), c(2), c(3)];
            }
            m.metal = if pbr.get("metallicFactor").is_some() { f(pbr.get("metallicFactor")).unwrap_or(0.0) } else { 1.0 };
            if let Some(r) = f(pbr.get("roughnessFactor")) {
                m.rough = r;
            }
            if let Some(bt) = pbr.get("baseColorTexture") {
                m.tex[0] = tex_for(g, bt, true);
                if let Some(tt) = bt.get("extensions").and_then(|e| e.get("KHR_texture_transform")) {
                    let v = |k: &str, i: usize| tt.get(k).and_then(|a| a.get(i)).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
                    m.tex_transform = [v("scale", 0), v("scale", 1), v("offset", 0), v("offset", 1)];
                }
            }
            if let Some(mr) = pbr.get("metallicRoughnessTexture") {
                m.tex[1] = tex_for(g, mr, false);
            }
        }
        if let Some(t) = j.get("normalTexture") {
            m.tex[4] = tex_for(g, t, false);
        }
        if let Some(t) = j.get("emissiveTexture") {
            m.tex[5] = tex_for(g, t, false);
        }
        if let Some(t) = j.get("occlusionTexture") {
            m.tex[2] = tex_for(g, t, false);
        }
        if set_gl_states {
            // CULL_MODES[CULL_BACK] = gl.BACK; CULL_MODES[CULL_NONE] is no face
            m.which_face = if m.double_sided { 0 } else { crate::gl::BACK };
        }
        m
    }
}

/// Anim.slerpQuaternion(time, q, x, y, z, w): slerp between the keys around `time` of the x anim
/// (perc not clamped: before the first key it extrapolates)
fn slerp_quaternion(time: f64, anims: &mut [crate::anim::Anim]) -> [f32; 4] {
    if anims.len() < 4 || anims[0].keys.is_empty() {
        return [f32::NAN; 4];
    }
    let i1 = anims[0].key_index(time);
    let mut i2 = i1 + 1;
    if i2 >= anims[0].keys.len() {
        i2 = anims[0].keys.len() - 1;
    }
    let at = |anims: &[crate::anim::Anim], i: usize| [0, 1, 2, 3].map(|k| anims[k].keys.get(i).map_or(f64::NAN, |key| key.value) as f32);
    if i1 == i2 {
        return at(anims, i1);
    }
    let (t1, t2) = (anims[0].keys[i1].time, anims[0].keys[i2].time);
    let perc = (time - t1) / (t2 - t1);
    quat_slerp(at(anims, i1), at(anims, i2), perc)
}

/// gl-matrix quat.slerp (Float32Array in and out, math in doubles)
fn quat_slerp(a: [f32; 4], b: [f32; 4], t: f64) -> [f32; 4] {
    let a = a.map(|v| v as f64);
    let mut b = b.map(|v| v as f64);
    let mut cosom = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    if cosom < 0.0 {
        cosom = -cosom;
        b = b.map(|v| -v);
    }
    let (s0, s1) = if 1.0 - cosom > 0.000001 {
        let omega = cosom.acos();
        let sinom = omega.sin();
        (((1.0 - t) * omega).sin() / sinom, (t * omega).sin() / sinom)
    } else {
        (1.0 - t, t)
    };
    [0, 1, 2, 3].map(|k| (s0 * a[k] + s1 * b[k]) as f32)
}

impl Node {
    /// setAnim(path, name, anims): stored under the action name and played at once
    fn set_anim(&mut self, path: AnimPath, name: &str, track: AnimTrack) {
        let idx = match self.anim_actions.iter().position(|(n, _)| n == name) {
            Some(i) => i,
            None => {
                self.anim_actions.push((name.to_string(), vec![]));
                self.anim_actions.len() - 1
            }
        };
        let paths = &mut self.anim_actions[idx].1;
        match paths.iter_mut().find(|(p, _)| *p == path) {
            Some(e) => e.1 = track.clone(),
            None => paths.push((path, track.clone())),
        }
        self.play_track(path, track);
    }

    fn play_track(&mut self, path: AnimPath, track: AnimTrack) {
        match path {
            AnimPath::Translation => self.anim_trans = Some(track),
            AnimPath::Rotation => self.anim_rot = Some(track),
            AnimPath::Scale => self.anim_scale = Some(track),
            AnimPath::Weights => self.anim_weights = Some(track),
        }
    }

    /// setAnimAction(name): an empty or unknown name keeps what plays
    fn set_anim_action(&mut self, name: &str) {
        if name.is_empty() {
            return;
        }
        let Some((_, paths)) = self.anim_actions.iter().find(|(n, _)| n == name) else { return };
        for (p, t) in paths.clone() {
            self.play_track(p, t);
        }
    }

    /// updateMatrix: translate, rotate (quaternion), scale; the glTF `matrix` is not used
    fn update_matrix(&mut self, mesh: Option<usize>, num_meshes: usize) {
        let mut m = glm::identity();
        if let Some(t) = self.translation {
            m = glm::translate(&m, t);
        }
        if let Some(r) = self.rotation {
            m = glm::multiply(&m, &from_quat(r));
        }
        if let Some(s) = self.scale {
            m = glm::scale(&m, s);
        }
        self.mat = m;
        if let Some(i) = mesh {
            self.mesh = (i < num_meshes).then_some(i);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// gltfMesh: geometry from a primitive

const LINES: u32 = 0x0001;

impl Prim {
    /// the material part of the gltfMesh constructor (v4): baseColorFactor as is (undefined when
    /// absent), metallic/roughness 1 when absent and null (no override) when 0
    fn material_props(&mut self, raw: &[serde_json::Value]) {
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
    fn create_mesh(&self, cgl: &mut Cgl) -> Mesh {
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
            4 => Some(crate::gl::TRIANGLES),
            1 => Some(LINES),
            3 => Some(crate::gl::LINE_STRIP),
            0 => Some(crate::gl::POINTS),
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

    /// GltfTargetsRenderer.renderStart: the "gltftarget" module (offsets from the target texture times the
    /// weights) on the current shader. false: nothing bound.
    fn morph_start(&mut self, cgl: &mut Cgl, v5: bool) -> bool {
        let weights = self.weights.clone();
        let Some(md) = self.morph.as_mut() else { return false };
        if md.tex.is_none() {
            use crate::texture::{Filter, PixelFormat, Texture, Wrap};
            let Some(px) = md.pixels.take() else { return false };
            // initFromData uploads with the texture's flip (true): the last row first
            let flipped: Vec<f32> = px.chunks(md.w * 4).rev().flatten().copied().collect();
            // initFromData: v4 linear + repeat, v5 nearest (which forces clamp)
            let (f, w) = if v5 { (Filter::Nearest, Wrap::ClampToEdge) } else { (Filter::Linear, Wrap::Repeat) };
            md.tex = Some(Texture::from_f32(&cgl.gl, md.w as i32, md.h as i32, f, w, PixelFormat::Rgba32F, &flipped));
        }
        // v5 declares MOD_ROWSGEOM / MOD_ROWSTARGET only with weights; without them its shader does not
        // compile in cables. Here the mesh is then drawn without the module.
        if v5 && weights.is_none() {
            return false;
        }
        let tex = md.tex.clone().unwrap();
        let modi = md.modifier.get_or_insert_with(|| {
            let mut m = crate::shadermod::ShaderModifier::new();
            let body = if v5 { include_str!("../shaders/ops/Ops.Gl.GLTF.GltfScene_v5/att_targets.vert") } else { include_str!("../shaders/ops/Ops.Gl.GLTF.GltfScene_v4/att_targets.vert") };
            m.add_module(crate::shadermod::ModuleDef {
                title: "gltftarget".into(),
                name: "MODULE_VERTEX_POSITION",
                priority: -2,
                src_head_vert: include_str!("../shaders/ops/Ops.Gl.GLTF.GltfScene_v5/att_targets_head.vert").into(),
                src_body_vert: body.into(),
                ..Default::default()
            });
            m.add_uniform(crate::cgl::Stage::Vert, "MOD_targetTexInfo", UniformValue::F4([0.0; 4]));
            m.add_uniform(crate::cgl::Stage::Vert, "MOD_targetTex", UniformValue::Tex(1));
            m.add_uniform(crate::cgl::Stage::Undeclared, "MOD_weights", UniformValue::FArr(vec![]));
            m
        });
        modi.push_texture("MOD_targetTex", tex);
        match &weights {
            Some(w) => {
                modi.set_uniform(cgl, "MOD_weights", UniformValue::FArr(w.iter().map(|&x| x as f32).collect()));
                modi.set_uniform(cgl, "MOD_targetTexInfo", UniformValue::F4([md.w as f32, md.h as f32, md.rows_per_target as f32, w.len() as f32]));
                modi.define("MOD_NUM_WEIGHTS", &w.len().max(1).to_string());
                if v5 {
                    modi.define("MOD_ROWSGEOM", &format!("{}.0", md.rows_per_geom));
                    modi.define("MOD_ROWSTARGET", &format!("{}.0", md.rows_per_target * md.rows_per_geom));
                }
            }
            None => modi.define("MOD_NUM_WEIGHTS", "1"),
        }
        modi.bind(cgl);
        cgl.push_model_matrix();
        true
    }

    /// GltfTargetsRenderer.renderFinish
    fn morph_finish(&mut self, cgl: &mut Cgl) {
        cgl.pop_model_matrix();
        if let Some(m) = self.morph.as_mut().and_then(|m| m.modifier.as_mut()) {
            m.unbind(cgl);
        }
    }
}

/// Geometry while it is built: attributes as the JavaScript holds them (`None` = no attribute).
struct Work {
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
fn at(a: &[f32], i: usize) -> f32 {
    a.get(i).copied().unwrap_or(f32::NAN)
}

/// one attribute of geom.unIndex()
fn remap(data: &[f32], size: usize, idx: &[u32]) -> Vec<f32> {
    let mut out = Vec::with_capacity(idx.len() * size);
    for &i in idx {
        for k in 0..size {
            out.push(at(data, i as usize * size + k));
        }
    }
    out
}

/// vec3.normalize (stores f32)
fn normalize(v: [f64; 3]) -> [f32; 3] {
    let mut len = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if len > 0.0 {
        len = 1.0 / len.sqrt();
    }
    [(v[0] * len) as f32, (v[1] * len) as f32, (v[2] * len) as f32]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    let (a, b) = (a.map(|x| x as f64), b.map(|x| x as f64));
    [(a[1] * b[2] - a[2] * b[1]) as f32, (a[2] * b[0] - a[0] * b[2]) as f32, (a[0] * b[1] - a[1] * b[0]) as f32]
}

fn vec3_at(a: &[f32], i: usize) -> [f32; 3] {
    [at(a, i * 3), at(a, i * 3 + 1), at(a, i * 3 + 2)]
}

impl Work {
    fn from_geometry(g: &Geometry, colors: Option<Vec<f32>>) -> Work {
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

    fn into_geometry(self) -> Geometry {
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
    fn is_indexed(&self) -> bool {
        self.vertices.is_empty() || !self.indices.is_empty()
    }

    /// geom.unIndex(false, dontCalcNormals): every attribute remapped with its itemSize
    fn un_index(&mut self, calc_normals: bool) {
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
    fn calculate_normals(&mut self, smooth: bool) {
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
    fn calc_tangents_bitangents(&mut self) {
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
fn build_prim(p: &json::mesh::Primitive, acc: &[AccBuf], opts: LoadOptions) -> Prim {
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
fn linear_to_srgb(x: f64) -> f64 {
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
fn calc_vertex_colors(a: &AccBuf) -> Vec<f32> {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn test_scene(calc_normals: CalcNormals) -> Gltf {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../conformance/cases/assets/gltf-test.glb")).unwrap();
        Gltf::parse(&bytes, LoadOptions { normals_xzy: false, vertices_xzy: false, calc_normals, v5: false, set_gl_states: false, gpu_instancing: false }).unwrap()
    }

    #[test]
    fn nodes_and_hierarchy() {
        let g = test_scene(CalcNormals::Auto);
        let names: Vec<&str> = g.nodes.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, ["Root", "Box", "Pyramid", "Tip", "Cam", "Lonely"]);
        let roots: Vec<bool> = g.nodes.iter().map(|n| !n.is_child).collect();
        assert_eq!(roots, [true, false, false, false, true, true]);
        assert_eq!(g.nodes[0].children, [1, 2]);
        assert_eq!(g.nodes[3].mesh, Some(0));
        assert_eq!(g.nodes[4].camera, Some(0));
        assert_eq!(g.version, 2);
        assert!(g.max_time.is_empty());
    }

    #[test]
    fn geometry_from_primitives() {
        let g = test_scene(CalcNormals::Auto);
        let bx = &g.meshes[0].prims[0].geom;
        assert_eq!((bx.vertices.len(), bx.indices.len(), bx.tex_coords.len()), (72, 36, 48));
        // given normals are kept; calcTangentsBitangents runs anyway ("Auto" != "Never")
        assert_eq!(&bx.normals[0..3], &[0.0, 0.0, 1.0]);
        assert_eq!(bx.tangents.len(), 72);
        // pyramid without normals: unindexed with flat normals (6 triangles)
        let pyr = &g.meshes[1].prims[0].geom;
        assert_eq!((pyr.vertices.len(), pyr.indices.len(), pyr.normals.len()), (54, 0, 54));
        assert_eq!(&pyr.normals[0..3], &[0.0, -1.0, 0.0]);
        // calcTangentsBitangents filled zero texcoords before giving up on the missing indices
        assert_eq!((pyr.tex_coords.len(), pyr.tangents.len()), (36, 0));
        // "Force Smooth": stays indexed, normals averaged over the shared corners
        let g = test_scene(CalcNormals::ForceSmooth);
        let pyr = &g.meshes[1].prims[0].geom;
        assert_eq!((pyr.vertices.len(), pyr.indices.len()), (15, 18));
        assert!((pyr.normals[13] - 1.0).abs() < 1e-6, "apex normal points up: {:?}", &pyr.normals[12..15]);
    }

    #[test]
    fn bounds() {
        let g = test_scene(CalcNormals::Auto);
        assert_eq!(g.meshes[0].bounds.min, [-0.5, -0.5, -0.5]);
        assert_eq!(g.meshes[0].bounds.max, [0.5, 0.5, 0.5]);
        // one set of corners per node with a mesh
        assert_eq!(g.bounding_points.len(), 4 * 6);
        // an untouched box still counts the origin once applied
        let mut b = BBox::default();
        b.apply_bbox(&BBox::default());
        assert_eq!((b.min, b.max), ([0.0; 3], [0.0; 3]));
        assert_eq!(b.max_axis(), 1.0);
    }

    /// corpus scan-portrait (only when the gitignored .corpus export is there): uint16 indices,
    /// "Calc Normals" saved as `false` = smooth normals
    #[test]
    fn corpus_scan_portrait() {
        let Ok(bytes) = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../.corpus/Dyya_Scan-Portrait/61e41f15cdd28a6bf059eea1_AD.glb")) else { return };
        let g = Gltf::parse(&bytes, LoadOptions { normals_xzy: false, vertices_xzy: false, calc_normals: CalcNormals::ForceSmooth, v5: false, set_gl_states: false, gpu_instancing: false }).unwrap();
        assert_eq!(g.nodes.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["Polygon Reduction", "AD"]);
        let geom = &g.meshes[0].prims[0].geom;
        assert_eq!((geom.vertices.len(), geom.indices.len(), geom.normals.len()), (55805 * 3, 320364, 55805 * 3));
        assert!(geom.vertices.iter().chain(&geom.normals).all(|v| v.is_finite()));
        let b = &g.meshes[0].bounds;
        assert!((b.min[0] - -0.25369739532470705).abs() < 1e-6 && (b.max[1] - 0.2661072313785553).abs() < 1e-6);
    }

    #[test]
    fn quaternion_matrix() {
        assert_eq!(from_quat([0.0, 0.0, 0.0, -1.0]), glm::identity());
        let h = std::f64::consts::FRAC_PI_4; // 90° about y
        let p = transform_mat4([1.0, 0.0, 0.0], &from_quat([0.0, h.sin() as f32, 0.0, h.cos() as f32]));
        assert!(p[0].abs() < 1e-6 && (p[2] + 1.0).abs() < 1e-6, "{:?}", p);
    }
}
