//! Ops.Gl.Meshes.Rectangle*, FullscreenRectangle*, RectangleFrame_v2, Ops.Gl.InteractiveRectangle_v2 and Ops.Graphics.Meshes.Rectangle_v4.

use crate::cgl::{Geometry, Mesh, Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, MAX_CELLS, Op, PortId, Value};
use crate::ops::Registry;
use crate::ops::gl::meshes::common::{rebuild_mesh, rebuild_mesh_allow_empty};
use crate::glm;
use laterna_base_gl as gl;
use std::rc::Rc;

// Ops.Graphics.Meshes.Rectangle_v4 ---------------------------------------------------------------

struct RectangleV4 {
    draw: PortId,
    width: PortId,
    height: PortId,
    pivot: [PortId; 2],
    axis: PortId,
    flip: [PortId; 2],
    grid: [PortId; 2],
    trigger: PortId,
    geom_out: PortId,
    mesh: Option<Mesh>,
    dirty: bool,
}

pub fn rectangle_v4(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    Box::new(RectangleV4 {
        draw: b.in_bool("Render Mesh", true),
        width: b.in_float("width", 1.0),
        height: b.in_float("height", 1.0),
        pivot: [b.in_string("pivot x", "center"), b.in_string("pivot y", "center")],
        axis: b.in_string("axis", "xy"),
        flip: [b.in_bool("Flip TexCoord X", false), b.in_bool("Flip TexCoord Y", true)],
        grid: [b.in_float("num columns", 1.0), b.in_float("num rows", 1.0)],
        trigger: b.out_trigger("trigger"),
        geom_out: b.out_object("geometry"),
        mesh: None,
        dirty: true,
    })
}

impl RectangleV4 {
    fn scaled(&self, e: &Engine) -> bool {
        !e.is_linked(self.geom_out)
    }

    fn rebuild(&mut self, e: &mut Engine) {
        let xz = e.get(self.axis).as_str() == "xz";
        let (mut w, mut h) = (e.num(self.width), e.num(self.height));
        if self.scaled(e) {
            w = 1.0;
            h = 1.0;
        }
        let x = match e.get(self.pivot[0]).as_str().as_str() { "right" => -w / 2.0, "left" => w / 2.0, _ => 0.0 };
        let y = match e.get(self.pivot[1]).as_str().as_str() { "top" => -h / 2.0, "bottom" => h / 2.0, _ => 0.0 };
        let cols = e.limit("Rectangle columns", e.num(self.grid[0]).round().max(1.0), MAX_CELLS);
        let rows = e.limit("Rectangle rows", e.num(self.grid[1]).round().max(1.0), (MAX_CELLS / cols).floor()) as usize;
        let cols = cols as usize;
        let (sc, sr) = (w / cols as f64, h / rows as f64);
        let mut g = Geometry::default();
        for r in 0..=rows {
            for c in 0..=cols {
                let vx = (c as f64 * sc - w / 2.0 + x) as f32;
                let vy = (r as f64 * sr - h / 2.0 + y) as f32;
                if xz { g.vertices.extend([vx, 0.0, vy]) } else { g.vertices.extend([vx, vy, 0.0]) }
                g.tex_coords.extend([(c as f64 / cols as f64) as f32, (r as f64 / rows as f64) as f32]);
                if xz {
                    g.normals.extend([0.0, 1.0, 0.0]);
                    g.tangents.extend([0.0, 0.0, 0.0]);
                    g.bitangents.extend([0.0, 0.0, 1.0]);
                } else {
                    g.normals.extend([0.0, 0.0, 1.0]);
                    g.tangents.extend([1.0, 0.0, 0.0]);
                    g.bitangents.extend([0.0, 1.0, 0.0]);
                }
            }
        }
        for c in 0..cols {
            for r in 0..rows {
                let ind = (c + (cols + 1) * r) as u32;
                let (v1, v2, v3, v4) = (ind, ind + 1, ind + cols as u32 + 1, ind + 1 + cols as u32 + 1);
                if xz { g.indices.extend([v1, v3, v2, v2, v3, v4]) } else { g.indices.extend([v1, v2, v3, v3, v2, v4]) }
            }
        }
        if e.bool(self.flip[1]) {
            for i in (0..g.tex_coords.len()).step_by(2) { g.tex_coords[i + 1] = 1.0 - g.tex_coords[i + 1]; }
        }
        if e.bool(self.flip[0]) {
            for i in (0..g.tex_coords.len()).step_by(2) { g.tex_coords[i] = 1.0 - g.tex_coords[i]; }
        }
        rebuild_mesh(e, &mut self.mesh, &g);
        // geomOut.setRef(geom) (at its real size when linked, see scaled)
        e.set(self.geom_out, Value::Obj(Rc::new(g)));
        self.dirty = false;
    }
}

impl Op for RectangleV4 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        // width/height only change the scale matrix unless the geometry output is used
        if (p == self.width || p == self.height) && self.scaled(e) {
            return;
        }
        self.dirty = true;
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.dirty {
            self.rebuild(e);
        }
        if let Some(mesh) = &self.mesh {
            if e.bool(self.draw) {
                let scaled = self.scaled(e);
                if scaled {
                    let (w, h) = (e.num(self.width) as f32, e.num(self.height) as f32);
                    let xz = e.get(self.axis).as_str() == "xz";
                    e.cgl.push_model_matrix();
                    e.cgl.scale_model(if xz { [w, 1.0, h] } else { [w, h, 1.0] });
                }
                e.cgl.draw(mesh);
                if scaled {
                    e.cgl.pop_model_matrix();
                }
            }
        }
        e.trigger(self.trigger);
    }
}

// Ops.Gl.Meshes.Rectangle_v2 (old op, in exports only): geometry at the port size, no scale matrix -

struct RectangleV2 {
    width: PortId,
    height: PortId,
    pivot: [PortId; 2],
    grid: [PortId; 2],
    axis: PortId,
    active: PortId,
    trigger: PortId,
    geom_out: PortId,
    mesh: Option<Mesh>,
    dirty: bool,
    /// v1 (Ops.Gl.Meshes.Rectangle): builds at construction and on every change, so its geometry output is set
    /// even when the op is never rendered (patches feed it to RenderGeometry)
    eager: bool,
}

pub fn rectangle_v1(b: &mut Builder) -> Box<dyn Op> {
    rectangle(b, true)
}

pub fn rectangle_v2(b: &mut Builder) -> Box<dyn Op> {
    rectangle(b, false)
}

fn rectangle(b: &mut Builder, eager: bool) -> Box<dyn Op> {
    b.in_trigger("render");
    let trigger = b.out_trigger("trigger");
    let op = RectangleV2 {
        width: b.in_float("width", 1.0),
        height: b.in_float("height", 1.0),
        // inSwitch without default, then .set("center") / .set("xy") in the constructor
        pivot: [b.in_string("pivot x", "center"), b.in_string("pivot y", "center")],
        grid: [b.in_float("num columns", 1.0), b.in_float("num rows", 1.0)],
        axis: b.in_string("axis", "xy"),
        active: b.in_bool("Active", true),
        trigger,
        geom_out: b.out_object("geometry"),
        mesh: None,
        dirty: true,
        eager,
    };
    let mut op = op;
    if eager {
        op.rebuild(b.e);
    }
    Box::new(op)
}

impl RectangleV2 {
    fn rebuild(&mut self, e: &mut Engine) {
        let xz = e.get(self.axis).as_str() == "xz";
        let (w, h) = (e.num(self.width), e.num(self.height));
        let x = match e.get(self.pivot[0]).as_str().as_str() { "right" => -w / 2.0, "left" => w / 2.0, _ => 0.0 };
        let y = match e.get(self.pivot[1]).as_str().as_str() { "top" => -h / 2.0, "bottom" => h / 2.0, _ => 0.0 };
        let cols = e.limit("Rectangle columns", crate::ops::js::js_round(e.num(self.grid[0])).max(1.0), MAX_CELLS);
        let rows = e.limit("Rectangle rows", crate::ops::js::js_round(e.num(self.grid[1])).max(1.0), (MAX_CELLS / cols).floor()) as usize;
        let cols = cols as usize;
        let (sc, sr) = (w / cols as f64, h / rows as f64);
        let mut g = Geometry::default();
        for r in 0..=rows {
            for c in 0..=cols {
                let vx = (c as f64 * sc - w / 2.0 + x) as f32;
                let vy = (r as f64 * sr - h / 2.0 + y) as f32;
                if xz { g.vertices.extend([vx, 0.0, vy]) } else { g.vertices.extend([vx, vy, 0.0]) }
                g.tex_coords.extend([(c as f64 / cols as f64) as f32, (1.0 - r as f64 / rows as f64) as f32]);
                if xz {
                    g.normals.extend([0.0, 1.0, 0.0]);
                    g.tangents.extend([1.0, 0.0, 0.0]);
                    g.bitangents.extend([0.0, 0.0, 1.0]);
                } else {
                    g.normals.extend([0.0, 0.0, 1.0]);
                    g.tangents.extend([-1.0, 0.0, 0.0]);
                    g.bitangents.extend([0.0, -1.0, 0.0]);
                }
            }
        }
        for c in 0..cols {
            for r in 0..rows {
                let ind = (c + (cols + 1) * r) as u32;
                let (v1, v2, v3, v4) = (ind, ind + 1, ind + cols as u32 + 1, ind + 1 + cols as u32 + 1);
                g.indices.extend([v1, v3, v2, v2, v3, v4]);
            }
        }
        rebuild_mesh(e, &mut self.mesh, &g);
        // v1: geomOut.set(null); geomOut.set(geom) — v2: setRef(geom)
        if self.eager {
            e.set(self.geom_out, Value::None);
        }
        e.set(self.geom_out, Value::Obj(Rc::new(g)));
        self.dirty = false;
    }
}

impl Op for RectangleV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p != self.active {
            self.dirty = true;
            if self.eager {
                self.rebuild(e);
            }
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if e.cgl.current_effect.is_some() {
            return; // checkOpNotInTextureEffect
        }
        if self.dirty {
            self.rebuild(e);
        }
        if let Some(mesh) = &self.mesh {
            if e.bool(self.active) {
                e.cgl.draw(mesh);
            }
        }
        e.trigger(self.trigger);
    }
}

// Ops.Gl.Meshes.RectangleFrame_v2 ----------------------------------------------------------------------

struct RectangleFrame {
    w: PortId,
    h: PortId,
    th: PortId,
    px: PortId,
    py: PortId,
    trigger: PortId,
    geom_out: PortId,
    sides: [PortId; 4],
    active: PortId,
    mesh: Option<Mesh>,
    /// geom.texCoords, made on the first create only
    tex_coords: Vec<f32>,
}

pub fn rectangle_frame_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let w = b.in_float("Width", 1.0);
    let h = b.in_float("Height", 1.0);
    let th = b.in_float("Thickness", -0.1);
    let px = b.in_string("pivot x", "center");
    let py = b.in_string("pivot y", "center");
    let trigger = b.out_trigger("trigger");
    let geom_out = b.out_object("Geometry");
    let sides = [b.in_bool("Draw Top", true), b.in_bool("Draw Bottom", true), b.in_bool("Draw Left", true), b.in_bool("Draw Right", true)];
    let active = b.in_bool("Active", true);
    Box::new(RectangleFrame { w, h, th, px, py, trigger, geom_out, sides, active, mesh: None, tex_coords: vec![] })
}

impl RectangleFrame {
    fn create(&mut self, e: &mut Engine) {
        let (w, h, th) = (e.num(self.w), e.num(self.h), e.num(self.th));
        let mut x = -w / 2.0;
        let mut y = -h / 2.0;
        match e.get(self.px).as_str().as_str() {
            "right" => x = -w,
            "left" => x = 0.0,
            _ => {}
        }
        match e.get(self.py).as_str().as_str() {
            "top" => y = -h,
            "bottom" => y = 0.0,
            _ => {}
        }
        let v = [x, y, 0.0, x + w, y, 0.0, x + w, y + h, 0.0, x, y + h, 0.0, x - th, y - th, 0.0, x + w + th, y - th, 0.0, x + w + th, y + h + th, 0.0, x - th, y + h + th, 0.0];
        let [top, bottom, left, right] = self.sides.map(|p| e.bool(p));
        let mut ind: Vec<u32> = vec![];
        if bottom {
            ind.extend([0, 1, 4, 1, 5, 4]);
        }
        if right {
            ind.extend([1, 2, 5, 5, 2, 6]);
        }
        if top {
            ind.extend([7, 6, 3, 6, 2, 3]);
        }
        if left {
            ind.extend([0, 4, 3, 4, 7, 3]);
        }
        if self.tex_coords.is_empty() {
            self.tex_coords = v.chunks(3).flat_map(|p| [(p[0] / w - 0.5) as f32, (p[1] / h - 0.5) as f32]).collect();
        }
        let g = Geometry {
            vertices: v.iter().map(|x| *x as f32).collect(),
            tex_coords: self.tex_coords.clone(),
            normals: [0.0, 0.0, 1.0].repeat(8),
            tangents: [1.0, 0.0, 0.0].repeat(8),
            bitangents: [0.0, 1.0, 0.0].repeat(8),
            indices: ind,
        };
        if let Some(mut m) = self.mesh.take() {
            m.dispose(&e.cgl.gl);
        }
        self.mesh = Some(Mesh::new(&e.cgl.gl, &g));
        e.cgl.state.vao = 0;
        e.set(self.geom_out, Value::Obj(Rc::new(g)));
    }
}

impl Op for RectangleFrame {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if [self.w, self.px, self.py, self.h, self.th].contains(&p) || self.sides.contains(&p) {
            if let Some(mut m) = self.mesh.take() {
                m.dispose(&e.cgl.gl);
            }
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.mesh.is_none() {
            self.create(e);
        }
        if let (true, Some(m)) = (e.bool(self.active), &self.mesh) {
            e.cgl.draw(m);
        }
        e.trigger(self.trigger);
    }
}

// Ops.Gl.InteractiveRectangle_v2 ----------------------------------------------------------------------
// Renders its rectangle and reports its screen bounds; the pointer outputs stay false/0 (no DOM, no pointer).

struct InteractiveRectangle {
    trigger: PortId,
    w: PortId,
    h: PortId,
    px: PortId,
    py: PortId,
    axis: PortId,
    render_rect: PortId,
    active: PortId,
    geom_out: PortId,
    bounds: [PortId; 4], // Top, Left, Right, Bottom
    mesh: Option<Mesh>,
    /// divAlign (only set for centered pivots, as in the op)
    align: [f64; 2],
}

pub fn interactive_rectangle_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Trigger in");
    let trigger = b.out_trigger("Trigger out");
    let w = b.in_float("Width", 1.0);
    let h = b.in_float("Height", 1.0);
    b.in_string("ID", "");
    b.in_string("Class", "");
    let px = b.in_string("Pivot x", "center");
    let py = b.in_string("Pivot y", "center");
    let axis = b.in_string("Axis", "xy");
    b.in_bool("Is Interactive", true);
    let render_rect = b.in_bool("Render Rectangle", true);
    b.in_bool("Show Boundings", true);
    b.in_string("Cursor", "pointer");
    let active = b.in_bool("Render", true);
    let geom_out = b.out_object("geometry");
    b.out_number("Pointer Hover");
    b.out_number("Pointer Down");
    b.out_number("Pointer X");
    b.out_number("Pointer Y");
    let bounds = [b.out_number("Top"), b.out_number("Left"), b.out_number("Right"), b.out_number("Bottom")];
    b.out_trigger("Left Click");
    b.out_object("Dom Element");
    let mut op = InteractiveRectangle { trigger, w, h, px, py, axis, render_rect, active, geom_out, bounds, mesh: None, align: [0.0; 2] };
    op.rebuild(b.e);
    Box::new(op)
}

impl InteractiveRectangle {
    fn rebuild(&mut self, e: &mut Engine) {
        let (w, h) = (e.num(self.w), e.num(self.h));
        let (mut x, mut y) = (0.0, 0.0);
        match e.get(self.px).as_str().as_str() {
            "center" => self.align[0] = -w / 2.0,
            "right" => x = -w / 2.0,
            "left" => x = w / 2.0,
            _ => {}
        }
        match e.get(self.py).as_str().as_str() {
            "center" => self.align[1] = -h / 2.0,
            "top" => y = -h / 2.0,
            "bottom" => y = h / 2.0,
            _ => {}
        }
        let axis = e.get(self.axis).as_str();
        let (mut verts, mut tc, mut norms) = (vec![], vec![], vec![]);
        for r in 0..=1 {
            for c in 0..=1 {
                verts.push((c as f64 * w - w / 2.0 + x) as f32);
                if axis == "xz" {
                    verts.push(0.0);
                }
                verts.push((r as f64 * h - h / 2.0 + y) as f32);
                if axis == "xy" {
                    verts.push(0.0);
                }
                tc.extend([c as f32, 1.0 - r as f32]);
                if axis == "xz" {
                    norms.extend([0.0, 1.0, 0.0]);
                }
                if axis == "xy" {
                    norms.extend([0.0, 0.0, -1.0]);
                }
            }
        }
        let g = Geometry { vertices: verts, tex_coords: tc, normals: norms, indices: vec![0, 2, 1, 1, 2, 3], ..Default::default() };
        if let Some(mut m) = self.mesh.take() {
            m.dispose(&e.cgl.gl);
        }
        self.mesh = Some(Mesh::new(&e.cgl.gl, &g));
        e.cgl.state.vao = 0;
        e.set(self.geom_out, Value::None);
        e.set(self.geom_out, Value::Obj(Rc::new(g)));
    }

    /// updateDivSize: the rectangle's corners in canvas pixels
    fn update_bounds(&self, e: &mut Engine) {
        use crate::ops::gl::matrix::transform::transform_mat4;
        let mv = crate::glm::multiply(&e.cgl.v_matrix, &e.cgl.m_matrix);
        let p = e.cgl.p_matrix;
        let (cw, ch) = (e.cgl.width as f64, e.cgl.height as f64);
        let (w, h) = (e.num(self.w), e.num(self.h));
        let a = self.align;
        let corners = [[a[0], a[1]], [a[0] + w, a[1]], [a[0], a[1] + h], [a[0] + w, a[1] + h]].map(|[x, y]| {
            // pos is a Float32Array vec3
            let pos = transform_mat4([x as f32 as f64, y as f32 as f64, 0.0], &mv);
            let t = transform_mat4(pos, &p);
            (t[0] * cw / 2.0 + cw / 2.0, ch - (t[1] * ch / 2.0 + ch / 2.0))
        });
        let fold = |f: fn(f64, f64) -> f64, k: usize| corners.iter().map(|c| if k == 0 { c.0 } else { c.1 }).reduce(f).unwrap();
        let (left, top) = (fold(f64::min, 0), fold(f64::min, 1));
        let (right, bottom) = (fold(f64::max, 0), fold(f64::max, 1));
        for (port, v) in self.bounds.iter().zip([top, left, right, bottom]) {
            e.set_num(*port, v);
        }
    }
}

impl Op for InteractiveRectangle {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if [self.axis, self.px, self.py, self.w, self.h].contains(&p) {
            self.rebuild(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        self.update_bounds(e);
        if let (true, true, Some(m)) = (e.bool(self.active), e.bool(self.render_rect), &self.mesh) {
            e.cgl.draw(m);
        }
        e.trigger(self.trigger);
    }
}

// ---------------------------------------------------------------------------------------------
// Ops.Gl.Meshes.FullscreenRectangle_v2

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
        unsafe { (e.cgl.gl.Clear)(laterna_base_gl::DEPTH_BUFFER_BIT) };
        e.cgl.pop_p_matrix();
        e.cgl.pop_model_matrix();
        e.cgl.pop_view_matrix();
        if fit {
            e.cgl.pop_viewport();
        }
        e.trigger(self.trigger);
    }
}

// ---------------------------------------------------------------------------------------------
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

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.InteractiveRectangle_v2", interactive_rectangle_v2);
    r.insert("Ops.Gl.Meshes.FullscreenRectangle_v2", fullscreen_rectangle_v2);
    r.insert("Ops.Gl.Meshes.FullscreenRectangle", fullscreen_rectangle_v1);
    r.insert("Ops.Gl.Meshes.Rectangle_v2", rectangle_v2);
    r.insert("Ops.Gl.Meshes.Rectangle_v4", rectangle_v4);
    r.insert("Ops.Gl.Meshes.Rectangle", rectangle_v1);
    r.insert("Ops.Gl.Meshes.RectangleFrame_v2", rectangle_frame_v2);
    r.insert("Ops.Graphics.Meshes.Rectangle_v4", rectangle_v4);
}
