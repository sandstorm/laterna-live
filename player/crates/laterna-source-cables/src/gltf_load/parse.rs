//! Gltf::parse: the .glb container and its JSON into the scene (nodes, meshes, materials, textures, animations).

use super::*;
use crate::glm::{self};
use gltf::json;
use std::rc::Rc;
use std::sync::atomic::Ordering;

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
                    json::validation::Checked::Valid(json::animation::Interpolation::Step) => laterna_algo_keyframes::easing::ABSOLUTE,
                    json::validation::Checked::Valid(json::animation::Interpolation::CubicSpline) => laterna_algo_keyframes::easing::CUBICSPLINE,
                    _ => laterna_algo_keyframes::easing::LINEAR,
                };
                let out = |i: usize| output.get(i).map_or(f64::NAN, |&v| v as f64);
                let anims: Vec<laterna_algo_keyframes::Anim> = (0..nc)
                    .map(|k| {
                        let mut keys = vec![];
                        // no key at time 0: the first value (index k, also for cubic splines) at 0
                        if input.first().is_some_and(|&t| t != 0.0) {
                            keys.push(laterna_algo_keyframes::Key::new(0.0, out(k), ease));
                        }
                        for (j, &t) in input.iter().enumerate() {
                            // cubic spline: [inTangent, value, outTangent]; the tangents are not used by the easing
                            let v = if ease == laterna_algo_keyframes::easing::CUBICSPLINE { out(j * nc * 3 + k + nc) } else { out(j * nc + k) };
                            keys.push(laterna_algo_keyframes::Key::new(t as f64, v, ease));
                        }
                        laterna_algo_keyframes::Anim::new(keys, laterna_algo_keyframes::Loop::Off)
                    })
                    .collect();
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
}

/// gltfNode's EXT_mesh_gpu_instancing: a matrix per instance from TRANSLATION / ROTATION / SCALE
/// (raw accessor values; the count of the first attribute). None without instances.
pub(super) fn instance_matrices(raw: &serde_json::Value, node: usize, acc: &[AccBuf]) -> Option<Rc<Vec<f32>>> {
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
