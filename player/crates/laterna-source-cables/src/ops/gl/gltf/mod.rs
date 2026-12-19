//! Ops.Gl.GLTF.GltfScene_v4, GltfNode_v2, GltfGeometry, GltfSetMaterial and GltfTexture. The glTF runtime (parsing,
//! nodes, meshes, bounds, v4 material properties) is in gltf_load.
//!
//! cgl.tempData.currentScene (set by the scene op while its children run, read by GltfNode) is a
//! thread-local here: ops run synchronously on one thread, and the scene restores the previous
//! value after its "Next" trigger, as the JavaScript does.
//!
//! Not ported (see gltf_load): Draco, skins, morph targets, animation playback, the "Materials"
//! object form (material name -> shader, no native producer), the "Hide Nodes" string array,
//! "GLTF Extensions Used" / "Anims" (string arrays). The editor-only parts (Show Structure,
//! bounds helpers) do nothing.

mod current_scene;
mod gltf_geometry;
mod gltf_node;
mod gltf_scene;
mod gltf_set_material;
mod gltf_texture;
mod image_texture;

use crate::ops::Registry;
use gltf_geometry::gltf_geometry;
use gltf_node::gltf_node_v2;
use gltf_scene::{gltf_scene_v4, gltf_scene_v5};
use gltf_set_material::gltf_set_material;
use gltf_texture::{gltf_texture, gltf_texture_v2};

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.GLTF.GltfGeometry", gltf_geometry);
    r.insert("Ops.Gl.GLTF.GltfNode_v2", gltf_node_v2);
    r.insert("Ops.Gl.GLTF.GltfScene_v4", gltf_scene_v4);
    r.insert("Ops.Gl.GLTF.GltfScene_v5", gltf_scene_v5);
    r.insert("Ops.Gl.GLTF.GltfSetMaterial", gltf_set_material);
    r.insert("Ops.Gl.GLTF.GltfTexture_v2", gltf_texture_v2);
    r.insert("Ops.Gl.GLTF.GltfTexture", gltf_texture);
}
