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

use crate::cgl::{Geometry, Mesh};
use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::glm;
use crate::gltf_load::{CalcNormals, Gltf, LoadOptions};
use crate::ops::Registry;
use crate::ops::gl::textures::texture::{decode, upload};
use crate::texture::{Filter, Texture, Wrap};
use std::cell::RefCell;
use std::rc::Rc;

type Scene = Rc<RefCell<Gltf>>;

thread_local! {
    /// cgl.tempData.currentScene
    static CURRENT_SCENE: RefCell<Option<Scene>> = const { RefCell::new(None) };
}

fn current_scene() -> Option<Scene> {
    CURRENT_SCENE.with(|c| c.borrow().clone())
}

fn set_current_scene(s: Option<Scene>) -> Option<Scene> {
    CURRENT_SCENE.with(|c| std::mem::replace(&mut *c.borrow_mut(), s))
}

/// The "Calc Normals" switch; old patches saved `false`, which is == false like "Force Smooth".
fn calc_normals_mode(v: &Value) -> CalcNormals {
    match v {
        Value::Str(s) if &**s == "Force Smooth" => CalcNormals::ForceSmooth,
        Value::Str(s) if &**s == "Auto" => CalcNormals::Auto,
        Value::Str(s) if &**s == "Never" => CalcNormals::Never,
        Value::None | Value::Arr(_) | Value::Obj(_) => CalcNormals::Other,
        _ if v.num() == 0.0 => CalcNormals::ForceSmooth,
        _ => CalcNormals::Other,
    }
}

/// CGL.MESHES.getSimpleCube, drawn when the file could not be loaded
fn error_cube(e: &mut Engine) -> Mesh {
    let g = Geometry {
        vertices: vec![-1., -1., 1., 1., -1., 1., 1., 1., 1., -1., 1., 1., -1., -1., -1., 1., -1., -1., 1., 1., -1., -1., 1., -1., -1., 1., -1., 1., 1., -1., 1., 1., 1., -1., 1., 1., -1., -1., -1., 1., -1., -1., 1., -1., 1., -1., -1., 1., 1., -1., -1., 1., -1., 1., 1., 1., 1., 1., 1., -1., -1., -1., -1., -1., -1., 1., -1., 1., 1., -1., 1., -1.],
        tex_coords: vec![0., 1., 1., 1., 1., 0., 0., 0., 1., 1., 1., 0., 0., 0., 0., 1., 0., 0., 0., 1., 1., 1., 1., 0., 1., 0., 0., 0., 0., 1., 1., 1., 1., 1., 1., 0., 0., 0., 0., 1., 0., 1., 1., 1., 1., 0., 0., 0.],
        indices: vec![0, 1, 2, 0, 2, 3, 4, 6, 5, 4, 7, 6, 8, 10, 9, 8, 11, 10, 12, 13, 14, 12, 14, 15, 16, 18, 17, 16, 19, 18, 20, 21, 22, 20, 22, 23],
        normals: vec![0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0.],
        tangents: vec![0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1.],
        bitangents: vec![-1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., -1.],
    };
    let m = Mesh::new(&e.cgl.gl, &g);
    e.cgl.state.vao = 0;
    m
}

// Ops.Gl.GLTF.GltfScene_v4 ------------------------------------------------------------------------

struct GltfSceneV4 {
    data: PortId,
    file: PortId,
    render: PortId,
    camera: PortId,
    animation: PortId,
    center: PortId,
    rescale: PortId,
    rescale_size: PortId,
    time_in: PortId,
    timeline: PortId,
    looping: PortId,
    norm_format: PortId,
    vert_format: PortId,
    calc_normals: PortId,
    materials: PortId,
    use_mat_props: PortId,
    active: PortId,
    next_before: PortId,
    next: PortId,
    generator: PortId,
    version: PortId,
    anim_length: PortId,
    anim_time: PortId,
    json_out: PortId,
    points: PortId,
    bounds_out: PortId,
    finished: PortId,
    loading: PortId,

    gltf: Option<Scene>,
    finished_loading: bool,
    loading_error: bool,
    error_mesh: Option<Mesh>,
    /// the camera node (gltfCamera)
    cam: Option<usize>,
    max_time: f64,
    last_time: f64,
    do_center: bool,
    bounds_center: [f32; 3],
    /// parsed `data` port: names of hidden nodes
    hidden_nodes: Vec<String>,
    /// data.nodeOrders (v5)
    node_orders: Vec<(String, f64)>,
    ready: bool,
    needs_mat_update: bool,
    /// GltfScene_v5: "Use Material Textures", "Set gl states", "Loaded"
    v5: Option<V5Ports>,
}

#[derive(Clone, Copy)]
struct V5Ports {
    use_mat_tex_props: PortId,
    set_gl_states: PortId,
    gpu_instancing: PortId,
    loaded: PortId,
}

pub fn gltf_scene_v4(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let data = b.in_string("data", "");
    b.hide(data);
    let file = b.in_string("glb File", "");
    let render = b.in_bool("Draw", true);
    let camera = b.in_string("Camera", "None");
    let animation = b.in_string("Animation", "");
    b.in_trigger("Show Structure");
    let center = b.in_string("Center", "XYZ");
    let rescale = b.in_bool("Rescale", true);
    let rescale_size = b.in_float("Rescale Size", 2.5);
    let time_in = b.in_float("Time", 0.0);
    let timeline = b.in_bool("Sync to timeline", false);
    let looping = b.in_bool("Loop", true);
    let norm_format = b.in_string("Normals Format", "XYZ");
    let vert_format = b.in_string("Vertices Format", "XYZ");
    let calc_normals = b.in_string("Calc Normals", "Auto");
    let materials = b.in_object("Materials");
    b.in_array("Hide Nodes");
    let use_mat_props = b.in_bool("Use Material Properties", false);
    let active = b.in_bool("Active", true);
    let next_before = b.out_trigger("Render Before");
    let next = b.out_trigger("Next");
    let generator = b.out_string("Generator");
    let version = b.out_number("GLTF Version");
    b.out_array("GLTF Extensions Used");
    let anim_length = b.out_number("Anim Length");
    let anim_time = b.out_number("Anim Time");
    let json_out = b.out_object("Json");
    b.out_array("Anims");
    let points = b.out_array("BoundingPoints");
    let bounds_out = b.out_object("Bounds");
    let finished = b.out_trigger("Finished");
    let loading = b.out_number("Loading");
    Box::new(GltfSceneV4 {
        data, file, render, camera, animation, center, rescale, rescale_size, time_in, timeline, looping, norm_format, vert_format, calc_normals, materials, use_mat_props, active,
        next_before, next, generator, version, anim_length, anim_time, json_out, points, bounds_out, finished, loading,
        gltf: None,
        finished_loading: false,
        loading_error: false,
        error_mesh: None,
        cam: None,
        max_time: 0.0,
        last_time: 0.0,
        do_center: false,
        bounds_center: [0.0; 3],
        hidden_nodes: vec![],
        node_orders: vec![],
        ready: false,
        needs_mat_update: true,
        v5: None,
    })
}

/// GltfScene_v5: the v4 scene with GltfMaterial (materialPropUniforms, scene-loaded textures),
/// "Mikkt" normals (a no-op in cables: geomMikkt returns at once) and v5's tangent handling.
/// Not ported: EXT_mesh_gpu_instancing, node orders from `data`, "Free Memory", material variants.
pub fn gltf_scene_v5(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let data = b.in_string("data", "");
    b.hide(data);
    let file = b.in_string("glb File", "");
    let render = b.in_bool("Draw", true);
    let camera = b.in_string("Camera", "None");
    let animation = b.in_string("Animation", "");
    b.in_trigger("Show Structure");
    let center = b.in_string("Center", "XYZ");
    let rescale = b.in_bool("Rescale", true);
    let rescale_size = b.in_float("Rescale Size", 2.5);
    let time_in = b.in_float("Time", 0.0);
    let timeline = b.in_bool("Sync to timeline", false);
    let looping = b.in_bool("Loop", true);
    let norm_format = b.in_string("Normals Format", "XYZ");
    let vert_format = b.in_string("Vertices Format", "XYZ");
    let calc_normals = b.in_string("Calc Normals", "Mikkt");
    b.in_array("Hide Nodes");
    let materials = b.in_object("Materials");
    let use_mat_props = b.in_bool("Use Material Properties", true);
    let use_mat_tex_props = b.in_bool("Use Material Textures", true);
    let set_gl_states = b.in_bool("Set gl states", false);
    let gpu_instancing = b.in_bool("Use GPU Instancing", true);
    b.in_string("Free Memory", "None");
    let active = b.in_bool("Active", true);
    let next_before = b.out_trigger("Render Before");
    let next = b.out_trigger("Next");
    let generator = b.out_string("Generator");
    let version = b.out_number("GLTF Version");
    b.out_array("GLTF Extensions Used");
    b.out_array("Variants Names");
    let anim_length = b.out_number("Anim Length");
    let anim_time = b.out_number("Anim Time");
    let json_out = b.out_object("Json");
    b.out_array("Anims");
    let points = b.out_array("BoundingPoints");
    let bounds_out = b.out_object("Bounds");
    let finished = b.out_trigger("Finished");
    let loading = b.out_number("Loading");
    let loaded = b.out_number("Loaded");
    Box::new(GltfSceneV4 {
        data, file, render, camera, animation, center, rescale, rescale_size, time_in, timeline, looping, norm_format, vert_format, calc_normals, materials, use_mat_props, active,
        next_before, next, generator, version, anim_length, anim_time, json_out, points, bounds_out, finished, loading,
        gltf: None,
        finished_loading: false,
        loading_error: false,
        error_mesh: None,
        cam: None,
        max_time: 0.0,
        last_time: 0.0,
        do_center: false,
        bounds_center: [0.0; 3],
        hidden_nodes: vec![],
        node_orders: vec![],
        ready: false,
        needs_mat_update: true,
        v5: Some(V5Ports { use_mat_tex_props, set_gl_states, gpu_instancing, loaded }),
    })
}

impl GltfSceneV4 {
    /// loadBin + parseGltf + finishLoading (synchronous; the conformance protocol waits for
    /// loading before the first frame)
    fn load(&mut self, e: &mut Engine) {
        if !e.bool(self.active) {
            return;
        }
        let name = e.get(self.file).as_str();
        if name.is_empty() || name == "null" {
            return;
        }
        e.set_num(self.loading, 1.0);
        let opts = LoadOptions { v5: self.v5.is_some(), set_gl_states: self.v5.is_some_and(|v| e.bool(v.set_gl_states)), gpu_instancing: self.v5.is_some_and(|v| e.bool(v.gpu_instancing)),
            normals_xzy: e.get(self.norm_format).as_str() == "X-ZY",
            vertices_xzy: e.get(self.vert_format).as_str() == "XZ-Y",
            calc_normals: calc_normals_mode(e.get(self.calc_normals)),
        };
        let parsed = match crate::ops::gl::textures::texture::resolve_asset(e, &name) {
            None => Err(format!("file not found: {}", name)),
            Some(path) => laterna_base_gl::without_turn(|| std::fs::read(&path).map_err(|err| err.to_string()).and_then(|b| Gltf::parse(&b, opts))),
        };
        // v5: the materials' textures (GltfTexture: ImageBitmap, flipped, anisotropic 4), loaded before
        // finishLoading continues (gltf.loadingTextures)
        let parsed = parsed.map(|mut g| {
            g.textures = vec![None; g.texture_requests.len()];
            for (i, r) in g.texture_requests.clone().into_iter().enumerate() {
                let Some(r) = r else { continue };
                let img = g.raw_json.get("images").and_then(|a| a.get(i)).cloned();
                let view = img.as_ref().and_then(|im| im.get("bufferView")).and_then(|v| v.as_u64()).and_then(|v| g.raw_json.get("bufferViews")?.get(v as usize).cloned());
                let (Some(view), Some(bin)) = (view, g.bin.clone()) else { continue };
                let off = view.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                let len = view.get("byteLength").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                let Some(bytes) = bin.get(off..off + len) else { continue };
                match crate::ops::gl::gltf::image_texture(e, bytes, r.filter, r.wrap, false, false) {
                    Ok((t, _, _)) => g.textures[i] = Some(t),
                    Err(err) => {
                        e.log.push(format!("GltfScene_v5 texture {}: {}", i, err));
                        // CGL.Texture.load's texture stays (empty) after an error
                        g.textures[i] = Some(e.cgl.empty_texture());
                    }
                }
            }
            g
        });
        if let Some(old) = self.gltf.take() {
            old.borrow_mut().dispose(&e.cgl);
        }
        self.max_time = 0.0;
        match parsed {
            Err(err) => {
                // gltf stays undefined: finishLoading shows the error cube (a file without the
                // glb magic is no error in the console either)
                if err != crate::gltf_load::NOT_GLB {
                    e.log.push(format!("GltfScene_v4 {}: {}", name, err));
                }
                self.finished_loading = true;
                self.loading_error = true;
                return;
            }
            Ok(g) => {
                if g.needs_draco {
                    e.log.push(format!("GltfScene_v4 {}: KHR_draco_mesh_compression needs a Draco op (not ported)", name));
                }
                e.set_num(self.version, g.version as f64);
                e.set(self.generator, Value::Str(g.json.asset.generator.clone().unwrap_or_default().into()));
                e.set(self.json_out, Value::Obj(g.json.clone()));
                self.gltf = Some(Rc::new(RefCell::new(g)));
            }
        }
        // finishLoading
        let scene = self.gltf.clone().unwrap();
        {
            let g = scene.borrow();
            e.set(self.bounds_out, Value::Obj(Rc::new(g.bounds.clone())));
        }
        self.hide_nodes_from_data();
        self.set_cam(e);
        let pts = scene.borrow().bounding_points.clone();
        e.set(self.points, Value::Arr(Rc::new(pts)));
        {
            // render(cgl, false, true, true, false, true, 0): node matrices, nothing drawn
            let mut g = scene.borrow_mut();
            for i in 0..g.nodes.len() {
                if !g.nodes[i].is_child {
                    g.render_node(&mut e.cgl, i, false, true, true, false, true);
                }
            }
        }
        self.update_center(e);
        self.update_animation(e);
        e.set_num(self.loading, 0.0);
        self.finished_loading = true;
        self.needs_mat_update = true;
        if let Some(v) = self.v5 {
            e.set_num(v.loaded, 1.0);
        }
    }

    /// updateMaterials: gltf.shaders from the GltfSetMaterial ops linked to "Materials" (their "Shader" and
    /// "Material Name" ports), by glTF material name. A single link is looked at again every frame. The
    /// other single-link form (an object of name -> shader) has no native producer.
    fn update_materials(&mut self, e: &Engine) {
        let Some(g) = &self.gltf else { return };
        let mut g = g.borrow_mut();
        g.shaders.clear();
        let has_value = !matches!(e.get(self.materials), Value::None);
        let links = &e.ports[self.materials].links;
        if links.len() == 1 && has_value {
            self.needs_mat_update = true;
        }
        if has_value {
            for &out in links {
                let op = e.ports[out].op;
                let (Some(ps), Some(pn)) = (e.find_port(op, "Shader"), e.find_port(op, "Material Name")) else { continue };
                let Some(shader) = e.shader(ps) else { continue };
                let name = e.get(pn).as_str();
                let hits: Vec<usize> = (0..g.raw_materials.len()).filter(|&i| g.raw_materials[i].get("name").and_then(|n| n.as_str()) == Some(&*name)).collect();
                for i in hits {
                    g.shaders.insert(i, shader);
                }
            }
        }
        if !(links.len() == 1 && has_value) {
            self.needs_mat_update = false;
        }
    }

    fn update_center(&mut self, e: &Engine) {
        let c = e.get(self.center).as_str();
        self.do_center = c != "None";
        if let Some(g) = &self.gltf {
            let g = g.borrow();
            self.bounds_center = g.bounds.center.map(|v| -v as f32);
            if c == "XZ" {
                self.bounds_center[1] = -g.bounds.min[1] as f32;
            }
        }
    }

    fn update_animation(&mut self, e: &mut Engine) {
        let Some(g) = &self.gltf else { return };
        let name = e.get(self.animation).as_str();
        g.borrow_mut().set_anim_action(&name);
        let g = g.borrow();
        let key = if name.is_empty() { g.max_time.first().map(|(n, _)| n.clone()) } else { Some(name) };
        let t = key.and_then(|k| g.max_time.iter().find(|(n, _)| *n == k).map(|(_, t)| *t)).unwrap_or(0.0);
        self.max_time = if t == 0.0 || t.is_nan() { -1.0 } else { t };
        drop(g);
        e.set_num(self.anim_length, self.max_time);
    }

    /// setCam: the node whose name is the "Camera" value (last match wins)
    fn set_cam(&mut self, e: &Engine) {
        self.cam = None;
        let Some(g) = &self.gltf else { return };
        let name = e.get(self.camera).as_str();
        for (i, n) in g.borrow().nodes.iter().enumerate() {
            if n.name == name {
                self.cam = Some(i);
            }
        }
    }

    /// loadData: the hidden `data` port holds JSON with { hiddenNodes: { name: true } }
    fn load_data(&mut self, e: &Engine) {
        let s = e.get(self.data).as_str();
        self.hidden_nodes.clear();
        self.node_orders.clear();
        if let Ok(serde_json::Value::Object(o)) = serde_json::from_str::<serde_json::Value>(&s) {
            if let Some(serde_json::Value::Object(h)) = o.get("hiddenNodes") {
                self.hidden_nodes = h.keys().cloned().collect();
            }
            if let Some(serde_json::Value::Object(h)) = o.get("nodeOrders") {
                self.node_orders = h.iter().map(|(k, v)| (k.clone(), v.as_f64().unwrap_or(f64::NAN))).collect();
            }
        }
        self.hide_nodes_from_data();
        // sortNodes(): every node sorts its children again at its next render
        if let Some(g) = &self.gltf {
            for n in &mut g.borrow_mut().nodes {
                n.needs_sort = true;
            }
        }
    }

    fn hide_nodes_from_data(&mut self) {
        let Some(g) = &self.gltf else { return };
        let mut g = g.borrow_mut();
        g.unhide_all();
        for name in &self.hidden_nodes {
            for i in g.find_nodes(name) {
                g.nodes[i].hidden = true;
            }
        }
        if self.v5.is_some() {
            for (name, order) in &self.node_orders {
                for i in g.find_nodes(name) {
                    g.nodes[i].order = *order;
                }
            }
        }
    }
}

impl Op for GltfSceneV4 {
    fn patch_loaded(&mut self, e: &mut Engine) {
        self.ready = true;
        self.load_data(e);
        self.load(e);
    }

    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.data {
            self.load_data(e);
        } else if p == self.animation {
            self.update_animation(e);
        } else if p == self.center {
            self.update_center(e);
        } else if p == self.camera {
            self.set_cam(e);
        } else if p == self.materials {
            self.needs_mat_update = true;
        }
        if !self.ready {
            return;
        }
        if p == self.file || p == self.vert_format || p == self.calc_normals || p == self.norm_format {
            self.load(e);
        } else if p == self.active {
            if e.bool(self.active) {
                self.load(e);
            } else if let Some(g) = self.gltf.take() {
                g.borrow_mut().dispose(&e.cgl);
            }
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if !self.finished_loading || !e.bool(self.active) {
            return;
        }
        if self.loading_error {
            if self.error_mesh.is_none() {
                self.error_mesh = Some(error_cube(e));
            }
            e.cgl.draw(self.error_mesh.as_ref().unwrap());
        }
        let mut time = if e.bool(self.timeline) { e.timer.time() } else { js_max0(e.num(self.time_in)) };
        if e.bool(self.looping) {
            time %= self.max_time;
            if time < self.last_time {
                e.trigger(self.finished);
            }
        } else if self.max_time > 0.0 && time >= self.max_time {
            e.trigger(self.finished);
        }
        self.last_time = time;

        e.cgl.push_model_matrix();
        e.set_num(self.anim_time, if time.is_nan() { 0.0 } else { time });

        let scene = self.gltf.clone();
        if let Some(g) = &scene {
            if e.bool(self.rescale) {
                let sc = (e.num(self.rescale_size) / g.borrow().bounds.max_axis()) as f32;
                e.cgl.scale_model([sc, sc, sc]);
            }
            if self.do_center {
                e.cgl.m_matrix = glm::translate(&e.cgl.m_matrix, self.bounds_center);
            }
        }

        let old = set_current_scene(scene.clone());
        e.trigger(self.next_before);
        if self.finished_loading && self.needs_mat_update {
            self.update_materials(e);
        }

        let cam = match (&scene, self.cam) {
            (Some(g), Some(c)) => Some(g.borrow().nodes[c].abs_mat),
            _ => None,
        };
        if let Some(abs) = cam {
            // gltfCamera.start: only the view matrix changes
            e.cgl.push_p_matrix();
            e.cgl.push_view_matrix();
            e.cgl.set_view(glm::invert(&abs).unwrap_or(glm::identity()));
        }
        if let Some(g) = &scene {
            let mut g = g.borrow_mut();
            g.time = time;
            g.use_mat_props = e.bool(self.use_mat_props);
            if let Some(v) = self.v5 {
                g.use_mat_tex_props = e.bool(v.use_mat_tex_props);
                g.set_gl_states = e.bool(v.set_gl_states);
            }
            let draw = e.bool(self.render);
            for i in 0..g.nodes.len() {
                if !g.nodes[i].is_child {
                    g.render_node(&mut e.cgl, i, false, !draw, false, false, false);
                }
            }
        }
        e.trigger(self.next);
        set_current_scene(old);
        e.cgl.pop_model_matrix();
        if cam.is_some() {
            e.cgl.pop_p_matrix();
            e.cgl.pop_view_matrix();
        }
    }
}

/// Math.max(0, v)
fn js_max0(v: f64) -> f64 {
    if v.is_nan() { v } else { v.max(0.0) }
}

// Ops.Gl.GLTF.GltfNode_v2 ---------------------------------------------------------------------------

struct GltfNodeV2 {
    name: PortId,
    trans: PortId,
    draw: PortId,
    childs: PortId,
    ignore_material: PortId,
    next: PortId,
    geom_out: PortId,
    found: PortId,
    node: Option<usize>,
    searched: bool,
    /// (scene, its load id) the node was looked up in
    scene: Option<(Scene, u64)>,
}

pub fn gltf_node_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let name = b.in_string("Node Name", "");
    let trans = b.in_bool("Transformation", true);
    let draw = b.in_bool("Draw Mesh", true);
    let childs = b.in_bool("Draw Childs", true);
    let ignore_material = b.in_bool("Ignore Material", true);
    b.in_bool("Use Scene Time", true);
    b.in_float("Time", 0.0);
    Box::new(GltfNodeV2 {
        name, trans, draw, childs, ignore_material,
        next: b.out_trigger("Next"),
        geom_out: b.out_object("Geometry"),
        found: b.out_number("Found"),
        node: None,
        searched: false,
        scene: None,
    })
}

impl Op for GltfNodeV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.name {
            e.set(self.geom_out, Value::None);
            self.node = None;
            self.searched = false;
            e.set_num(self.found, 0.0);
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let Some(scene) = current_scene() else {
            e.set_num(self.found, 0.0);
            return;
        };
        let loaded = scene.borrow().loaded;
        if !matches!(&self.scene, Some((s, l)) if Rc::ptr_eq(s, &scene) && *l == loaded) {
            self.scene = Some((scene.clone(), loaded));
            self.node = None;
            self.searched = false;
        }
        if self.node.is_none() && !self.searched {
            self.searched = true;
            let name = e.get(self.name).as_str();
            let g = scene.borrow();
            // nodesByName: a Map filled in node order, the last node of a name wins
            self.node = g.find_nodes(&name).last().copied();
            let geom = self.node.and_then(|i| g.nodes[i].mesh).and_then(|m| g.meshes[m].prims.first()).map(|p| p.geom.clone());
            drop(g);
            if let Some(n) = self.node {
                if scene.borrow().nodes[n].mesh.is_some() {
                    e.set(self.geom_out, geom.map(|g| Value::Obj(g)).unwrap_or(Value::None));
                }
            }
            e.set_num(self.found, if self.node.is_some() { 1.0 } else { 0.0 });
        }
        e.cgl.push_model_matrix();
        let trans = e.bool(self.trans);
        if let Some(n) = self.node {
            let mut g = scene.borrow_mut();
            if trans {
                e.cgl.push_model_matrix();
                g.transform(&mut e.cgl, n);
            }
            let (draw, childs, ign) = (e.bool(self.draw), e.bool(self.childs), e.bool(self.ignore_material));
            g.render_node(&mut e.cgl, n, !trans, !draw, ign, !childs, true);
        }
        e.trigger(self.next);
        if self.node.is_some() && trans {
            e.cgl.pop_model_matrix();
        }
        e.cgl.pop_model_matrix();
    }
}

// Ops.Gl.GLTF.GltfGeometry ------------------------------------------------------------------------

/// The geometry of a mesh of the current scene, by mesh name ("exact", "starts with", "contains") and
/// submesh (primitive) index; looked up again when the scene reloads.
struct GltfGeometry {
    name: PortId,
    match_mode: PortId,
    submesh: PortId,
    next: PortId,
    geom_out: PortId,
    found: PortId,
    /// the mesh was found (mesh != null in the JavaScript)
    has_mesh: bool,
    loaded: Option<u64>,
}

pub fn gltf_geometry(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Update");
    let name = b.in_string("Name", "default");
    let match_mode = b.in_string("Name Match", "exact");
    let submesh = b.in_float("Submesh", 0.0);
    Box::new(GltfGeometry {
        name,
        match_mode,
        submesh,
        next: b.out_trigger("Next"),
        geom_out: b.out_object("Geometry"),
        found: b.out_number("Found"),
        has_mesh: false,
        loaded: None,
    })
}

impl Op for GltfGeometry {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.name || p == self.match_mode || p == self.submesh {
            e.set(self.geom_out, Value::None);
            self.has_mesh = false;
            e.set_num(self.found, 0.0);
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let Some(scene) = current_scene() else { return };
        let loaded = scene.borrow().loaded;
        if self.loaded != Some(loaded) {
            self.has_mesh = false;
        }
        if !self.has_mesh {
            self.loaded = Some(loaded);
            let name = e.get(self.name).as_str();
            let mode = e.get(self.match_mode).as_str();
            // inInt: the saved value as an integer, Math.abs for the index
            let idx = (e.num(self.submesh) as i64).unsigned_abs() as usize;
            let g = scene.borrow();
            let mut geom = None;
            for m in &g.meshes {
                let matches = match &*mode {
                    "exact" => m.name == *name,
                    "contains" => m.name.contains(&*name),
                    _ => m.name.starts_with(&*name),
                };
                if matches {
                    // mesh = meshes[i]: set even when the submesh is missing
                    self.has_mesh = true;
                    if let Some(p) = m.prims.get(idx) {
                        geom = Some(p.geom.clone());
                        break;
                    }
                }
            }
            drop(g);
            let found = geom.is_some();
            e.set(self.geom_out, geom.map(|g| Value::Obj(g)).unwrap_or(Value::None));
            e.set_num(self.found, if found { 1.0 } else { 0.0 });
        }
        e.trigger(self.next);
    }
}

// Ops.Gl.GLTF.GltfSetMaterial ---------------------------------------------------------------------

/// A shader for a glTF material name; the scene reads both ports through the link ("Materials")
struct GltfSetMaterial {
    shader: PortId,
    name: PortId,
    out: PortId,
}

pub fn gltf_set_material(b: &mut Builder) -> Box<dyn Op> {
    let shader = b.in_object("Shader");
    let name = b.in_string("Material Name", "none");
    let out = b.out_object("Material");
    Box::new(GltfSetMaterial { shader, name, out })
}

impl Op for GltfSetMaterial {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.shader || p == self.name {
            // outMat.setRef(inShader.get() || cgl.getDefaultShader())
            let s = e.shader(self.shader).unwrap_or(e.cgl.default_shader());
            e.set_shader(self.out, s);
        }
    }
}

// Ops.Gl.GLTF.GltfTexture -------------------------------------------------------------------------

/// An image of the current scene's BIN chunk (by image name, or bufferView index), loaded with
/// CGL.Texture.load: flipped unless "Flip", premultiplied with "Pre Multiplied Alpha". The browser
/// decodes it asynchronously (the reference renders load frames meanwhile); here it is synchronous.
struct GltfTexture {
    name: PortId,
    filter: PortId,
    wrap: PortId,
    flip: PortId,
    unpack_alpha: PortId,
    out: PortId,
    width: PortId,
    height: PortId,
    ty: PortId,
    found: PortId,
    /// cgl_wrap: WRAP_REPEAT (0) until the Wrap port changes; a saved default "clamp to edge" stays repeat
    wrap_mode: crate::texture::Wrap,
    has_tex: bool,
    scene: Option<Scene>,
}

pub fn gltf_texture(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let name = b.in_string("Name", "");
    let filter = b.in_string("Filter", "mipmap");
    let wrap = b.in_string("Wrap", "clamp to edge");
    b.in_string("Anisotropic", "0");
    let flip = b.in_bool("Flip", false);
    let unpack_alpha = b.in_bool("Pre Multiplied Alpha", false);
    Box::new(GltfTexture {
        name,
        filter,
        wrap,
        flip,
        unpack_alpha,
        out: b.out_texture("Texture"),
        width: b.out_number("Width"),
        height: b.out_number("Height"),
        ty: b.out_string("Type"),
        found: b.out_number("Found"),
        wrap_mode: crate::texture::Wrap::Repeat,
        has_tex: false,
        scene: None,
    })
}

impl Op for GltfTexture {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        use crate::texture::Wrap;
        if p == self.wrap {
            match &*e.get(self.wrap).as_str() {
                "repeat" => self.wrap_mode = Wrap::Repeat,
                "mirrored repeat" => self.wrap_mode = Wrap::MirroredRepeat,
                "clamp to edge" => self.wrap_mode = Wrap::ClampToEdge,
                _ => {}
            }
        }
        if p == self.wrap || p == self.filter || p == self.name || p == self.flip || p == self.unpack_alpha {
            self.has_tex = false;
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        use crate::texture::Filter;
        let scene = current_scene();
        let same = match (&scene, &self.scene) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.has_tex = false;
        }
        if self.has_tex {
            return;
        }
        let Some(scene) = scene else { return };
        let g = scene.borrow();
        let Some(bin) = g.bin.clone() else { return };
        let Some(images) = g.raw_json.get("images").and_then(|v| v.as_array()) else { return };
        self.scene = Some(scene.clone());
        let name = e.get(self.name).as_str();
        let num: f64 = crate::ops::js::parse_float(&name);
        let img = images
            .iter()
            .filter(|im| im.get("name").and_then(|n| n.as_str()) == Some(&*name) || im.get("bufferView").and_then(|v| v.as_f64()) == Some(num))
            .last()
            .cloned();
        let Some(img) = img else {
            drop(g);
            let empty = e.cgl.empty_texture();
            self.has_tex = true;
            e.set_num(self.found, 0.0);
            e.set_num(self.width, empty.width as f64);
            e.set_num(self.height, empty.height as f64);
            e.set_texture(self.out, Some(empty));
            return;
        };
        let view = img.get("bufferView").and_then(|v| v.as_u64()).and_then(|i| g.raw_json.get("bufferViews")?.get(i as usize).cloned());
        drop(g);
        let Some(view) = view else { return };
        let off = view.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let len = view.get("byteLength").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let Some(bytes) = bin.get(off..off + len) else { return };
        let filter = match &*e.get(self.filter).as_str() {
            "nearest" => Filter::Nearest,
            "linear" => Filter::Linear,
            _ => Filter::Mipmap,
        };
        let (flip, premul) = (e.bool(self.flip), e.bool(self.unpack_alpha));
        match crate::ops::gl::gltf::image_texture(e, bytes, filter, self.wrap_mode, flip, premul) {
            Ok((tex, w, h)) => {
                e.set_num(self.width, w as f64);
                e.set_num(self.height, h as f64);
                e.set(self.ty, Value::Str(img.get("mimeType").and_then(|m| m.as_str()).unwrap_or("").into()));
                e.set_texture(self.out, Some(tex));
                e.set_num(self.found, 1.0);
            }
            Err(err) => e.log.push(format!("GltfTexture {}: {}", name, err)),
        }
        self.has_tex = true;
    }
}

// Ops.Gl.GLTF.GltfTexture_v2 ----------------------------------------------------------------------

/// A texture the current (v5) scene loaded for its materials, by image name. `oldScene` is never set in
/// the JavaScript, so the lookup runs on every trigger.
struct GltfTextureV2 {
    name: PortId,
    out: PortId,
    found: PortId,
}

pub fn gltf_texture_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let name = b.in_string("Name", "");
    Box::new(GltfTextureV2 { name, out: b.out_texture("Texture"), found: b.out_number("Found") })
}

impl Op for GltfTextureV2 {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let Some(scene) = current_scene() else { return };
        let name = e.get(self.name).as_str();
        let hit = {
            let g = scene.borrow();
            let images = g.raw_json.get("images").and_then(|a| a.as_array());
            (0..g.textures.len()).find_map(|i| {
                let n = images.and_then(|a| a.get(i)).and_then(|im| im.get("name")).and_then(|n| n.as_str());
                if n == Some(&*name) { g.textures[i].clone() } else { None }
            })
        };
        match hit {
            Some(t) => {
                e.set_num(self.found, 1.0);
                e.set_texture(self.out, Some(t));
            }
            None => {
                e.set_num(self.found, 0.0);
                let empty = e.cgl.empty_texture();
                e.set_texture(self.out, Some(empty));
            }
        }
    }
}

/// An encoded image as an RGBA8 texture (see `decode`). Returns (texture, w, h).
pub fn image_texture(e: &mut Engine, bytes: &[u8], filter: Filter, wrap: Wrap, flip: bool, premultiply: bool) -> Result<(std::rc::Rc<Texture>, usize, usize), String> {
    let img = laterna_base_gl::without_turn(|| decode(bytes, flip, premultiply))?;
    Ok((upload(e, &img, filter, wrap), img.width as usize, img.height as usize))
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.GLTF.GltfGeometry", gltf_geometry);
    r.insert("Ops.Gl.GLTF.GltfNode_v2", gltf_node_v2);
    r.insert("Ops.Gl.GLTF.GltfScene_v4", gltf_scene_v4);
    r.insert("Ops.Gl.GLTF.GltfScene_v5", gltf_scene_v5);
    r.insert("Ops.Gl.GLTF.GltfSetMaterial", gltf_set_material);
    r.insert("Ops.Gl.GLTF.GltfTexture_v2", gltf_texture_v2);
    r.insert("Ops.Gl.GLTF.GltfTexture", gltf_texture);
}
