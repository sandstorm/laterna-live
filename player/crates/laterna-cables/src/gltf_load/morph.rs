//! Morph targets (GltfTargetsRenderer): the targets as a float texture and the "gltftarget" shader module.

use super::*;
use crate::cgl::{Cgl, UniformValue};
use gltf::json;
use std::rc::Rc;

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
pub(super) fn morph_data(p: &json::mesh::Primitive, acc: &[AccBuf], v5: bool) -> Option<Box<Morph>> {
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

impl Prim {
    /// GltfTargetsRenderer.renderStart: the "gltftarget" module (offsets from the target texture times the
    /// weights) on the current shader. false: nothing bound.
    pub(super) fn morph_start(&mut self, cgl: &mut Cgl, v5: bool) -> bool {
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
            let body = if v5 { shader!("ops/Ops.Gl.GLTF.GltfScene_v5/att_targets.vert") } else { shader!("ops/Ops.Gl.GLTF.GltfScene_v4/att_targets.vert") };
            m.add_module(crate::shadermod::ModuleDef {
                title: "gltftarget".into(),
                name: "MODULE_VERTEX_POSITION",
                priority: -2,
                src_head_vert: shader!("ops/Ops.Gl.GLTF.GltfScene_v5/att_targets_head.vert").into(),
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
    pub(super) fn morph_finish(&mut self, cgl: &mut Cgl) {
        cgl.pop_model_matrix();
        if let Some(m) = self.morph.as_mut().and_then(|m| m.modifier.as_mut()) {
            m.unbind(cgl);
        }
    }
}
