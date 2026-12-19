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

use crate::cgl::{Geometry, Mesh};
use crate::glm::Mat4;
use gltf::json;
use std::rc::Rc;
use std::sync::atomic::AtomicU64;

mod accessors;
mod bounds;
mod material;
mod math;
mod mesh_groups;
mod morph;
mod node;
mod nodes;
mod parse;
mod primitive;
mod skin;
mod work;

use accessors::*;
pub use bounds::*;
pub use math::*;
pub use morph::*;
use primitive::*;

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
    pub anims: Vec<laterna_algo_keyframes::Anim>,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glm;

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
