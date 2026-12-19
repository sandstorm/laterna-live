//! Ops.Gl.Meshes.FullscreenRectangle_v2

use crate::cgl::{Geometry, Mesh, Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::glm;
use crate::ops::gl::meshes::common::rebuild_mesh_allow_empty;
use laterna_base_gl as gl;

struct FullscreenRectangleV2 {
    scale: PortId,
    offset: PortId,
    flip: [PortId; 2], // Y, X
    texture: PortId,
    trigger: PortId,
    shader: ShaderId,
    mesh: Option<crate::cgl::Mesh>,
    size: (i32, i32),
    built_flip: (bool, bool),
}

pub fn fullscreen_rectangle_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let scale = b.in_string("Scale", "Fit");
    let offset = b.in_float("Offset", 0.0);
    let flip = [b.in_bool("Flip Y", false), b.in_bool("Flip X", false)];
    let texture = b.in_texture("Texture");
    let trigger = b.out_trigger("trigger");
    let mut s = Shader::new("fullscreenrectangle", shader!("ops/Ops.Gl.Meshes.FullscreenRectangle_v2/att_shader.vert"), shader!("ops/Ops.Gl.Meshes.FullscreenRectangle_v2/att_shader.frag"));
    s.set_modules(&["MODULE_VERTEX_POSITION", "MODULE_COLOR", "MODULE_BEGIN_FRAG"]);
    s.add_uniform(Stage::Frag, "tex", UniformValue::Tex(0));
    s.add_uniform(Stage::Vert, "texScale", UniformValue::F2([1.0, 1.0]));
    s.add_uniform(Stage::Vert, "texOffset", UniformValue::F2([0.0, 0.0]));
    let shader = b.e.cgl.add_shader(s);
    Box::new(FullscreenRectangleV2 { scale, offset, flip, texture, trigger, shader, mesh: None, size: (0, 0), built_flip: (false, false) })
}

impl Op for FullscreenRectangleV2 {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let vp = e.cgl.viewport;
        let (w, h) = (vp[2], vp[3]);
        let flip = (e.bool(self.flip[0]), e.bool(self.flip[1]));
        if self.mesh.is_none() || self.size != (w, h) || self.built_flip != flip {
            let (wf, hf) = (w as f32, h as f32);
            let mut tc = if flip.0 { vec![1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0] } else { vec![1.0, 1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0] };
            if flip.1 {
                tc[0] = 0.0;
                tc[2] = 1.0;
                tc[4] = 0.0;
                tc[6] = 1.0;
            }
            let g = crate::cgl::Geometry {
                vertices: vec![wf, hf, 0.0, 0.0, hf, 0.0, wf, 0.0, 0.0, 0.0, 0.0, 0.0],
                tex_coords: tc,
                normals: [0.0, 0.0, 1.0].repeat(4),
                tangents: [-1.0, 0.0, 0.0].repeat(4),
                indices: vec![2, 1, 0, 3, 1, 2],
                ..Default::default()
            };
            // `if (!mesh) mesh = new CGL.Mesh(cgl, geom); else mesh.setGeom(geom);`
            let existed = self.mesh.is_some();
            if let Some(mut m) = self.mesh.take() {
                m.dispose(&e.cgl.gl);
            }
            self.mesh = Some(if existed { crate::cgl::Mesh::with_geom(&e.cgl.gl, &g) } else { crate::cgl::Mesh::new(&e.cgl.gl, &g) });
            e.cgl.state.vao = 0;
            self.size = (w, h);
            self.built_flip = flip;
        }
        let tex = e.texture(self.texture);
        let mode = e.get(self.scale).as_str();
        // updateTexScale ("Cover" crops the texture; "Fit" uses a viewport instead)
        let (mut sc, mut off) = ([1.0f32, 1.0], [0.0f32, 0.0]);
        if let (Some(t), "Cover", true) = (&tex, mode.as_str(), w > 0 && h > 0) {
            let tr = t.width as f64 / t.height as f64;
            let vr = w as f64 / h as f64;
            let o = e.num(self.offset);
            if tr > vr {
                let sx = vr / tr;
                sc = [sx as f32, 1.0];
                off = [((if flip.1 { -1.0 } else { 1.0 }) * o * (1.0 - sx) / 2.0) as f32, 0.0];
            } else {
                let sy = tr / vr;
                sc = [1.0, sy as f32];
                off = [0.0, ((if flip.0 { 1.0 } else { -1.0 }) * o * (1.0 - sy) / 2.0) as f32];
            }
        }
        {
            let s = &mut e.cgl.shaders[self.shader];
            s.set_uniform("texScale", UniformValue::F2(sc));
            s.set_uniform("texOffset", UniformValue::F2(off));
        }
        e.cgl.push_p_matrix();
        e.cgl.set_projection(glm::ortho(0.0, w as f64, h as f64, 0.0, -10.0, 1000.0));
        e.cgl.push_model_matrix();
        e.cgl.set_model(glm::identity());
        e.cgl.push_view_matrix();
        e.cgl.set_view(glm::identity());
        let fit = mode == "Fit" && tex.is_some();
        if let (true, Some(t)) = (fit, &tex) {
            let rat = t.width as f64 / t.height as f64;
            let (mut hh, mut ww) = (h as f64, h as f64 * rat);
            if ww > w as f64 {
                hh = w as f64 / rat;
                ww = w as f64;
            }
            let o = e.num(self.offset);
            // WebGL viewport takes integers: JavaScript passes floats and the browser truncates
            e.cgl.push_viewport(((w as f64 - ww) / 2.0 * (1.0 + o)) as i32, ((h as f64 - hh) / 2.0 * (1.0 - o)) as i32, ww as i32, hh as i32);
        }
        let mesh = self.mesh.take().unwrap();
        if let Some(t) = &tex {
            e.cgl.set_texture(0, t.tex);
            e.cgl.push_shader(self.shader);
            e.cgl.draw(&mesh);
            e.cgl.pop_shader();
        } else {
            e.cgl.draw(&mesh);
        }
        self.mesh = Some(mesh);
        unsafe { (e.cgl.gl.Clear)(gl::DEPTH_BUFFER_BIT) };
        e.cgl.pop_p_matrix();
        e.cgl.pop_model_matrix();
        e.cgl.pop_view_matrix();
        if fit {
            e.cgl.pop_viewport();
        }
        e.trigger(self.trigger);
    }
}

// Ops.Gl.Meshes.FullscreenRectangle (v1)
struct FullscreenRectangleV1 {
    scale: PortId,
    flip: [PortId; 2], // Y, X
    texture: PortId,
    trigger: PortId,
    shader: ShaderId,
    mesh: Option<Mesh>,
    size: (i32, i32),
}

pub fn fullscreen_rectangle_v1(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let scale = b.in_string("Scale", "Fit");
    let flip = [b.in_bool("Flip Y", false), b.in_bool("Flip X", false)];
    let texture = b.in_texture("Texture");
    let trigger = b.out_trigger("trigger");
    let mut s = Shader::new("fullscreenrectangle", shader!("ops/Ops.Gl.Meshes.FullscreenRectangle/att_shader.vert"), shader!("ops/Ops.Gl.Meshes.FullscreenRectangle/att_shader.frag"));
    s.set_modules(&["MODULE_VERTEX_POSITION", "MODULE_COLOR", "MODULE_BEGIN_FRAG"]);
    s.add_uniform(Stage::Undeclared, "tex", UniformValue::Tex(0));
    s.add_uniform(Stage::Undeclared, "aspectTex", UniformValue::F1(0.0));
    let shader = b.e.cgl.add_shader(s);
    Box::new(FullscreenRectangleV1 { scale, flip, texture, trigger, shader, mesh: None, size: (0, 0) })
}

impl Op for FullscreenRectangleV1 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if self.flip.contains(&p) {
            // rebuildFlip: mesh = null
            if let Some(mut m) = self.mesh.take() {
                m.dispose(&e.cgl.gl);
            }
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let vp = e.cgl.viewport;
        let (w, h) = (vp[2], vp[3]);
        if self.mesh.is_none() || self.size != (w, h) {
            let (wf, hf) = (w as f32, h as f32);
            let mut tc = if e.bool(self.flip[0]) { vec![1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0] } else { vec![1.0, 1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0] };
            if e.bool(self.flip[1]) {
                tc[0] = 0.0;
                tc[2] = 1.0;
                tc[4] = 0.0;
                tc[6] = 1.0;
            }
            let g = Geometry {
                vertices: vec![wf, hf, 0.0, 0.0, hf, 0.0, wf, 0.0, 0.0, 0.0, 0.0, 0.0],
                tex_coords: tc,
                normals: [0.0, 0.0, 1.0].repeat(4),
                tangents: [-1.0, 0.0, 0.0].repeat(4),
                indices: vec![2, 1, 0, 3, 1, 2],
                ..Default::default()
            };
            rebuild_mesh_allow_empty(e, &mut self.mesh, &g);
            self.size = (w, h);
        }
        let tex = e.texture(self.texture);
        e.cgl.push_p_matrix();
        e.cgl.set_projection(glm::ortho(0.0, w as f64, h as f64, 0.0, -10.0, 1000.0));
        e.cgl.push_model_matrix();
        e.cgl.set_model(glm::identity());
        e.cgl.push_view_matrix();
        e.cgl.set_view(glm::identity());
        let fit = e.get(self.scale).as_str() == "Fit" && tex.is_some();
        if let (true, Some(t)) = (fit, &tex) {
            let rat = t.width as f64 / t.height as f64;
            let (mut hh, mut ww) = (h as f64, h as f64 * rat);
            if ww > w as f64 {
                hh = w as f64 * 1.0 / rat;
                ww = w as f64;
            }
            // gl.viewport truncates the float arguments
            e.cgl.push_viewport(((w as f64 - ww) / 2.0) as i32, ((h as f64 - hh) / 2.0) as i32, ww as i32, hh as i32);
        }
        let mesh = self.mesh.take().unwrap();
        if let Some(t) = &tex {
            e.cgl.set_texture(0, t.tex);
            e.cgl.push_shader(self.shader);
            e.cgl.draw(&mesh);
            e.cgl.pop_shader();
        } else {
            e.cgl.draw(&mesh);
        }
        self.mesh = Some(mesh);
        unsafe { (e.cgl.gl.Clear)(gl::DEPTH_BUFFER_BIT) };
        e.cgl.pop_p_matrix();
        e.cgl.pop_model_matrix();
        e.cgl.pop_view_matrix();
        if fit {
            e.cgl.pop_viewport();
        }
        e.trigger(self.trigger);
    }
}
