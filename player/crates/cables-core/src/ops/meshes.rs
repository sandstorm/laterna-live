//! Mesh ops. Geometry is built exactly like the JavaScript ops (same vertex order and
//! texture coordinates) so shaders that use texCoord or the vertex index see the same input.

use crate::cgl::{Geometry, Mesh};
use crate::engine::{Builder, Engine, Op, PortId, MAX_CELLS};
use crate::glm::DEG2RAD;
use crate::engine::Value; // gl3
use std::rc::Rc; // gl3

fn rebuild_mesh(e: &mut Engine, mesh: &mut Option<Mesh>, g: &Geometry) {
    // cables: `if (!mesh) mesh = createMesh(geom); else mesh.setGeom(geom)`
    let existed = mesh.is_some();
    if let Some(mut m) = mesh.take() {
        m.dispose(&e.cgl.gl);
    }
    if !g.vertices.is_empty() {
        *mesh = Some(if existed { Mesh::with_geom(&e.cgl.gl, g) } else { Mesh::new(&e.cgl.gl, g) });
        e.cgl.state.vao = 0; // Mesh::new leaves no VAO bound
    }
}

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
        let cols = e.limit("Rectangle columns", super::math::js_round(e.num(self.grid[0])).max(1.0), MAX_CELLS);
        let rows = e.limit("Rectangle rows", super::math::js_round(e.num(self.grid[1])).max(1.0), (MAX_CELLS / cols).floor()) as usize;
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

// Ops.Graphics.Meshes.Sphere_v2 (exports: Ops.Gl.Meshes.Sphere_v2) --------------------------------

struct SphereV2 {
    radius: PortId,
    stacks: PortId,
    slices: PortId,
    limit: PortId,
    draw: PortId,
    trigger: PortId,
    geom_out: PortId,
    /// Sphere_v3: builds a unit sphere and scales the model matrix by the radius, unless the
    /// geometry output is linked (then the radius is built into the vertices)
    v3: bool,
    /// radius the vertices were built with
    built_radius: f64,
    mesh: Option<Mesh>,
    dirty: bool,
}

pub fn sphere_v2(b: &mut Builder) -> Box<dyn Op> {
    sphere(b, false)
}

pub fn sphere_v3(b: &mut Builder) -> Box<dyn Op> {
    sphere(b, true)
}

fn sphere(b: &mut Builder, v3: bool) -> Box<dyn Op> {
    b.in_trigger("render");
    let radius = b.in_float("radius", 0.5);
    let stacks = b.in_float("stacks", 32.0);
    let slices = b.in_float("slices", 32.0);
    let limit = b.in_float("Filloffset", 1.0);
    let draw = b.in_bool("Render", true);
    let trigger = b.out_trigger("trigger");
    let geom_out = b.out_object("geometry");
    Box::new(SphereV2 { radius, stacks, slices, limit, draw, trigger, geom_out, v3, built_radius: f64::NAN, mesh: None, dirty: true })
}

/// vec3.cross + vec3.normalize on Float32Array vectors (gl-matrix): double maths, f32 stores
fn cross_f32(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    let (a, b) = (a.map(|v| v as f64), b.map(|v| v as f64));
    [(a[1] * b[2] - a[2] * b[1]) as f32, (a[2] * b[0] - a[0] * b[2]) as f32, (a[0] * b[1] - a[1] * b[0]) as f32]
}
fn normalize_f32(a: [f32; 3]) -> [f32; 3] {
    let len = a.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>();
    if len > 0.0 {
        let inv = 1.0 / len.sqrt();
        a.map(|v| (v as f64 * inv) as f32)
    } else {
        a
    }
}

impl SphereV2 {
    fn rebuild(&mut self, e: &mut Engine) {
        let tau = std::f64::consts::PI * 2.0;
        let stacks = e.limit("Sphere stacks", e.num(self.stacks).max(2.0).ceil(), MAX_CELLS / 4.0);
        let slices = e.limit("Sphere slices", e.num(self.slices).max(3.0).ceil(), (MAX_CELLS / stacks).floor());
        let limit = (e.num(self.limit) * stacks).max(1.0).min(stacks);
        let radius = if self.do_scale(e) { 1.0 } else { e.num(self.radius) };
        let (ns, nl) = (stacks as usize, slices as usize);
        let mut g = Geometry::default();
        let mut o: u32 = 0;
        for i in 0..=ns {
            let v = (i as f64 / stacks - 0.5) * std::f64::consts::PI;
            let (y, a) = (v.sin(), v.cos());
            for j in (0..=nl).rev() {
                let u = (j as f64 / slices) * tau;
                let (x, z) = (u.cos() * a, u.sin() * a);
                g.vertices.extend([(x * radius) as f32, (y * radius) as f32, (z * radius) as f32]);
                g.tex_coords.extend([(j as f64 / slices) as f32, (i as f64 / (stacks + 1.0)) as f32]);
                let d = (x * x + y * y + z * z).sqrt();
                let n = [(x / d) as f32, (y / d) as f32, (z / d) as f32];
                g.normals.extend(n);
                let t = if y == d { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
                let tan = normalize_f32(cross_f32(n, t));
                g.tangents.extend(tan);
                g.bitangents.extend(cross_f32(tan, n));
            }
            if i == 0 || i as f64 > limit {
                continue;
            }
            let s = nl as u32;
            for _ in 0..nl {
                g.indices.extend([o, o + 1, o + s + 1, o + 1, o + s + 2, o + s + 1]);
                o += 1;
            }
            o += 1;
        }
        rebuild_mesh(e, &mut self.mesh, &g);
        self.built_radius = radius;
        self.dirty = false;
        e.set(self.geom_out, Value::Obj(Rc::new(g)));
    }
    /// Sphere_v3 doScale: the geometry output is not linked
    fn do_scale(&self, e: &Engine) -> bool {
        self.v3 && !e.is_linked(self.geom_out)
    }
}

impl Op for SphereV2 {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        // v3 checks the radius when drawing (it only rebuilds when the radius is in the vertices)
        if p != self.draw && !(self.v3 && p == self.radius) {
            self.dirty = true;
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let scale = self.do_scale(e);
        let want = if scale { 1.0 } else { e.num(self.radius) };
        if self.v3 && want != self.built_radius {
            self.dirty = true;
        }
        if self.dirty {
            self.rebuild(e);
        }
        if scale {
            let r = e.num(self.radius) as f32;
            e.cgl.push_model_matrix();
            e.cgl.scale_model([r, r, r]);
        }
        if e.bool(self.draw) {
            if let Some(mesh) = &self.mesh {
                e.cgl.draw(mesh);
            }
        }
        if scale {
            e.cgl.pop_model_matrix();
        }
        e.trigger(self.trigger);
    }
}

// Ops.Graphics.Meshes.Circle_v4 ------------------------------------------------------------------

struct CircleV4 {
    radius: PortId,
    inner: PortId,
    segments: PortId,
    percent: PortId,
    steps: PortId,
    invert_steps: PortId,
    mapping: PortId,
    spline: PortId,
    draw: PortId,
    trigger: PortId,
    geom_out: PortId,
    mesh: Option<Mesh>,
    dirty: bool,
    /// Circle_v3: "round" texture coordinates differ, and ring segments also start at i = 0
    v3: bool,
}

pub fn circle_v3(b: &mut Builder) -> Box<dyn Op> {
    circle(b, true)
}

pub fn circle_v4(b: &mut Builder) -> Box<dyn Op> {
    circle(b, false)
}

fn circle(b: &mut Builder, v3: bool) -> Box<dyn Op> {
    b.in_trigger("render");
    Box::new(CircleV4 {
        v3,
        radius: b.in_float("radius", 0.5),
        inner: b.in_float("innerRadius", 0.0),
        segments: b.in_float("segments", 40.0),
        percent: b.in_float("percent", 1.0),
        steps: b.in_float("steps", 0.0),
        invert_steps: b.in_bool("invertSteps", false),
        mapping: b.in_string("mapping", "flat"),
        spline: b.in_bool("Spline", false),
        draw: b.in_bool("Draw", true),
        trigger: b.out_trigger("trigger"),
        geom_out: b.out_object("geometry"),
        mesh: None,
        dirty: true,
    })
}

impl CircleV4 {
    fn calc(&mut self, e: &mut Engine) -> Result<(), String> {
        if e.bool(self.spline) {
            return Err("Circle_v4: Spline mode not implemented".into());
        }
        let segs = e.limit("Circle segments", e.num(self.segments).floor().max(3.0), MAX_CELLS);
        let radius = e.num(self.radius);
        let inner = e.num(self.inner);
        let perc = e.num(self.percent).max(0.0);
        let round = e.get(self.mapping).as_str() == "round";
        let end = e.limit("Circle segments", segs * perc, MAX_CELLS);
        let mut faces: Vec<[f32; 3]> = vec![];
        let mut tc: Vec<f32> = vec![];
        let (mut normals, mut tangents, mut bitangents) = (vec![], vec![], vec![]);
        let (mut old_x, mut old_y) = (0.0f64, 0.0f64);
        let (mut old_tx, mut old_ty) = (0.0f64, 0.0f64);
        let mut g;
        if inner <= 0.0 {
            let mut i = 0.0;
            while i <= end {
                let rad = (360.0 / segs) * i * DEG2RAD;
                let (x, y) = (rad.cos() * radius, rad.sin() * radius);
                let (tx, ty, tix, tiy) = if round && self.v3 {
                    (1.0 - i / segs, 0.0, 1.0 - i / segs, 1.0)
                } else if round {
                    (1.0 - (i + 1.0) / segs, 0.0, i / segs, 1.0)
                } else {
                    ((rad.cos() + 1.0) / 2.0, 1.0 - (rad.sin() + 1.0) / 2.0, 0.5, 0.5)
                };
                faces.extend([[0.0, 0.0, 0.0], [old_x as f32, old_y as f32, 0.0], [x as f32, y as f32, 0.0]]);
                tc.extend([tix, tiy, old_tx, old_ty, tx, ty].map(|v| v as f32));
                normals.extend([0.0, 0.0, 1.0f32].repeat(3));
                tangents.extend([1.0, 0.0, 0.0f32].repeat(3));
                bitangents.extend([0.0, -1.0, 0.0f32].repeat(3));
                (old_tx, old_ty, old_x, old_y) = (tx, ty, x, y);
                i += 1.0;
            }
            g = Geometry::from_faces(&faces);
            g.tex_coords = tc;
        } else {
            let steps = e.num(self.steps);
            let invert = e.bool(self.invert_steps);
            let (mut old_xi, mut old_yi, mut old_txi) = (0.0f64, 0.0f64, 0.0f64);
            let (mut tx, mut txi) = (0.0f64, 0.0f64);
            let mut count = 0i64;
            let mut i = 0.0;
            while i <= end {
                count += 1;
                let rad = (360.0 / segs) * i * DEG2RAD;
                let (x, y) = (rad.cos() * radius, rad.sin() * radius);
                let (xi, yi) = (rad.cos() * inner * radius, rad.sin() * inner * radius);
                if round {
                    tx = 1.0 - i / segs;
                    txi = tx;
                }
                let step = steps.trunc() as i64; // parseInt(steps)
                let emit = steps == 0.0 || (step != 0 && ((count % step == 0 && !invert) || (count % step != 0 && invert)));
                if (i > 0.0 || self.v3) && emit {
                    faces.extend([[xi, yi, 0.0], [old_x, old_y, 0.0], [x, y, 0.0]].map(|v| v.map(|c| c as f32)));
                    faces.extend([[old_xi, old_yi, 0.0], [old_x, old_y, 0.0], [xi, yi, 0.0]].map(|v| v.map(|c| c as f32)));
                    if round && !self.v3 {
                        let t = 1.0 - i / segs;
                        let t2 = 1.0 - (i + 1.0) / segs;
                        tc.extend([t2, 1.0, t, 0.0, t2, 0.0, t, 1.0, t, 0.0, t2, 1.0].map(|v| v as f32));
                    } else {
                        tc.extend([tx, 0.0, old_tx, 0.0, txi, 1.0, tx, 1.0, old_tx, 0.0, old_txi, 1.0].map(|v| v as f32));
                    }
                    normals.extend([0.0, 0.0, 1.0f32].repeat(6));
                    tangents.extend([1.0, 0.0, 0.0f32].repeat(6));
                    bitangents.extend([0.0, 0.0, -1.0f32].repeat(6));
                }
                (old_txi, old_tx, old_x, old_y, old_xi, old_yi) = (txi, tx, x, y, xi, yi);
                i += 1.0;
            }
            let _ = old_ty;
            g = Geometry::from_faces(&faces);
            if round { g.tex_coords = tc } else { g.map_tex_coords_2d() }
        }
        g.normals = normals;
        g.tangents = tangents;
        g.bitangents = bitangents;
        rebuild_mesh(e, &mut self.mesh, &g);
        // geomOut.setRef(geom): instancers and other geometry ops take it
        e.set(self.geom_out, Value::Obj(Rc::new(g)));
        self.dirty = false;
        Ok(())
    }
}

impl Op for CircleV4 {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if p != self.draw {
            self.dirty = true;
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.dirty {
            if let Err(err) = self.calc(e) {
                if !e.log.contains(&err) {
                    e.log.push(err);
                }
                self.dirty = false;
            }
        }
        if let (Some(mesh), true) = (&self.mesh, e.bool(self.draw)) {
            e.cgl.draw(mesh);
        }
        e.trigger(self.trigger);
    }
}

// Ops.Graphics.Meshes.Cube_v2 --------------------------------------------------------------------

struct CubeV2 {
    draw: PortId,
    size: [PortId; 3], // Width, Height, Length
    center: PortId,
    sides: [PortId; 6], // Top, Bottom, Left, Right, Front, Back
    trigger: PortId,
    geom_out: PortId,
    mesh: Option<Mesh>,
    dirty: bool,
}

pub fn cube_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let draw = b.in_bool("Render Mesh", true);
    let width = b.in_float("Width", 1.0);
    let len = b.in_float("Length", 1.0);
    let height = b.in_float("Height", 1.0);
    let center = b.in_bool("Center", true);
    b.in_string("Mapping", "Side");
    b.in_float("Bias", 0.0);
    b.in_bool("Flip X", true);
    let sides = [b.in_bool("Top", true), b.in_bool("Bottom", true), b.in_bool("Left", true), b.in_bool("Right", true), b.in_bool("Front", true), b.in_bool("Back", true)];
    Box::new(CubeV2 { draw, size: [width, height, len], center, sides, trigger: b.out_trigger("Next"), geom_out: b.out_object("geometry"), mesh: None, dirty: true })
}

impl CubeV2 {
    fn build(&mut self, e: &mut Engine) {
        let [mut x, mut y, mut z] = self.size.map(|p| e.num(p) as f32);
        let (mut nx, mut ny, mut nz) = (-x, -y, -z);
        if !e.bool(self.center) {
            (nx, ny, nz) = (0.0, 0.0, 0.0);
        } else {
            (x, y, z, nx, ny, nz) = (x * 0.5, y * 0.5, z * 0.5, nx * 0.5, ny * 0.5, nz * 0.5);
        }
        let mut g = Geometry::default();
        g.vertices = vec![
            nx, ny, z, x, ny, z, x, y, z, nx, y, z, nx, ny, nz, nx, y, nz, x, y, nz, x, ny, nz, nx, y, nz, nx, y, z, x, y, z, x, y, nz,
            nx, ny, nz, x, ny, nz, x, ny, z, nx, ny, z, x, ny, nz, x, y, nz, x, y, z, x, ny, z, nx, ny, nz, nx, ny, z, nx, y, z, nx, y, nz,
        ];
        for n in [[0., 0., 1.], [0., 0., -1.], [0., 1., 0.], [0., -1., 0.], [1., 0., 0.], [-1., 0., 0.]] {
            for _ in 0..4 {
                g.normals.extend(n);
            }
        }
        // "Side" mapping, Flip X on (the defaults): u0 and u1 swapped, bias 0
        let (u0, u1, v0, v1) = (1.0f32, 0.0f32, 0.0f32, 1.0f32);
        g.tex_coords = vec![
            u0, v1, u1, v1, u1, v0, u0, v0, u1, v1, u1, v0, u0, v0, u0, v1, u0, v0, u0, v1, u1, v1, u1, v0,
            u1, v0, u0, v0, u0, v1, u1, v1, u1, v1, u1, v0, u0, v0, u0, v1, u0, v1, u1, v1, u1, v0, u0, v0,
        ];
        let faces: [(usize, [u32; 6]); 6] = [
            (0, [8, 9, 10, 8, 10, 11]),   // top
            (1, [12, 13, 14, 12, 14, 15]), // bottom
            (2, [20, 21, 22, 20, 22, 23]), // left
            (3, [16, 17, 18, 16, 18, 19]), // right
            (5, [4, 5, 6, 4, 6, 7]),       // back
            (4, [0, 1, 2, 0, 2, 3]),       // front
        ];
        for (side, idx) in faces {
            if e.bool(self.sides[side]) {
                g.indices.extend(idx);
            }
        }
        if g.indices.is_empty() {
            if let Some(mut m) = self.mesh.take() {
                m.dispose(&e.cgl.gl);
            }
        } else {
            rebuild_mesh(e, &mut self.mesh, &g);
        }
        // geomOut.setRef(geom)
        e.set(self.geom_out, crate::engine::Value::Obj(std::rc::Rc::new(g)));
        self.dirty = false;
    }
}

impl Op for CubeV2 {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if p != self.draw {
            self.dirty = true;
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.dirty {
            self.build(e);
        }
        if let (Some(mesh), true) = (&self.mesh, e.bool(self.draw)) {
            e.cgl.draw(mesh);
        }
        e.trigger(self.trigger);
    }
}

// --- compat ---
// Ops.Graphics.Meshes.CablesLogo -----------------------------------------------------------------

/// build(): the logo vertices / 1000 * scale, planar texture coordinates, constant tangent
/// frame (tangents x, bitangents y, normals z). Shared with the old Ops.Gl.Meshes.CablesLogo.
pub fn cables_logo_geometry(scale: f64) -> Geometry {
    let vertices: Vec<f32> = CABLES_LOGO_VERTS.iter().map(|v| (v / 1000.0 * scale) as f32).collect();
    let axis = |k: usize| (0..vertices.len()).map(|i| if i % 3 == k { 1.0 } else { 0.0 }).collect::<Vec<f32>>();
    let mut g = Geometry { tangents: axis(0), bitangents: axis(1), normals: axis(2), ..Default::default() };
    g.vertices = vertices;
    g.map_tex_coords_2d();
    g.indices = CABLES_LOGO_INDICES.to_vec();
    g
}

struct CablesLogo {
    scale: PortId,
    draw: PortId,
    trigger: PortId,
    geom_out: PortId,
    mesh: Option<Mesh>,
}

pub fn cables_logo(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    Box::new(CablesLogo {
        scale: b.in_float("Scale", 1.0),
        draw: b.in_bool("Draw", true),
        trigger: b.out_trigger("trigger"),
        geom_out: b.out_object("Geometry"),
        mesh: None,
    })
}

impl Op for CablesLogo {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        // scale.onChange: dispose the mesh, rebuilt (and the geometry output set) at the next render
        if p == self.scale {
            if let Some(mut m) = self.mesh.take() {
                m.dispose(&e.cgl.gl);
            }
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.mesh.is_none() {
            let g = cables_logo_geometry(e.num(self.scale));
            rebuild_mesh(e, &mut self.mesh, &g);
            e.set(self.geom_out, crate::engine::Value::Obj(std::rc::Rc::new(g)));
        }
        if let (Some(mesh), true) = (&self.mesh, e.bool(self.draw)) {
            e.cgl.draw(mesh);
        }
        e.trigger(self.trigger);
    }
}

// logo data, copied from Ops.Graphics.Meshes.CablesLogo (identical in the old Ops.Gl.Meshes.CablesLogo)
static CABLES_LOGO_VERTS: [f64; 1311] = [14.4166, 163.754, 0.0, 18.4809, 210.763, 0.0, 54.9491, 204.346, 0.0, 42.7849, 158.762, 0.0, 22.5453, 257.772, 0.0, 67.1133, 249.93, 0.0, 109.532, 234.597, 0.0, 89.7001, 191.777, 0.0, 69.8685, 148.956, 0.0, 121.577, 173.384, 0.0, 94.8187, 134.563, 0.0, 148.336, 212.204, 0.0, 185.332, 186.28, 0.0, 150.011, 149.481, 0.0, 116.915, 116.086, 0.0, 174.431, 120.383, 0.0, 135.438, 94.0268, 0.0, 213.424, 146.739, 0.0, 241.515, 107.197, 0.0, 193.515, 87.7918, 0.0, 149.882, 69.1061, 0.0, 205.939, 53.4095, 0.0, 159.743, 42.0425, 0.0, 252.134, 64.7765, 0.0, 259.112, 21.5601, 0.0, 211.953, 17.6223, 0.0, 164.793, 13.6845, 0.0, 211.807, -19.1835, 0.0, 164.803, -15.1197, 0.0, 258.81, -23.2474, 0.0, 251.027, -67.8259, 0.0, 205.438, -55.6602, 0.0, 159.849, -43.4946, 0.0, 192.786, -90.46, 0.0, 150.007, -70.5651, 0.0, 235.565, -110.355, 0.0, 213.005, -149.583, 0.0, 174.326, -122.559, 0.0, 135.648, -95.5346, 0.0, 150.535, -150.933, 0.0, 117.14, -117.606, 0.0, 183.929, -184.259, 0.0, 149.313, -213.406, 0.0, 122.21, -174.782, 0.0, 95.1064, -136.159, 0.0, 90.1486, -193.307, 0.0, 70.1663, -150.569, 0.0, 110.131, -236.046, 0.0, 67.6335, -251.595, 0.0, 55.3747, -206.031, 0.0, 43.116, -160.467, 0.0, 18.9111, -212.474, 0.0, 14.7512, -165.479, 0.0, 23.071, -259.469, 0.0, -22.1816, -259.545, 0.0, -18.1173, -212.536, 0.0, -14.0529, -165.527, 0.0, -54.5854, -206.119, 0.0, -42.4212, -160.536, 0.0, -66.7496, -251.703, 0.0, -108.973, -236.672, 0.0, -89.239, -193.701, 0.0, -69.5049, -150.73, 0.0, -120.824, -175.76, 0.0, -94.4551, -136.336, 0.0, -147.193, -215.185, 0.0, -183.41, -190.469, 0.0, -148.964, -152.339, 0.0, -116.552, -117.859, 0.0, -173.286, -123.476, 0.0, -135.074, -95.8, 0.0, -211.498, -151.152, 0.0, -239.586, -111.835, 0.0, -192.467, -90.79, 0.0, -149.518, -70.8793, 0.0, -205.184, -55.8988, 0.0, -159.38, -43.8157, 0.0, -250.988, -67.9818, 0.0, -258.553, -23.6913, 0.0, -211.491, -19.5745, 0.0, -164.429, -15.4577, 0.0, -211.443, 17.4104, 0.0, -164.439, 13.3465, 0.0, -258.446, 21.4742, 0.0, -250.664, 66.0527, 0.0, -205.075, 53.8871, 0.0, -159.486, 41.7214, 0.0, -192.423, 88.6869, 0.0, -149.644, 68.7919, 0.0, -235.201, 108.582, 0.0, -212.641, 147.81, 0.0, -173.962, 120.786, 0.0, -135.284, 93.7614, 0.0, -150.171, 149.16, 0.0, -116.777, 115.833, 0.0, -183.566, 182.486, 0.0, -148.949, 211.632, 0.0, -121.846, 173.009, 0.0, -94.7427, 134.385, 0.0, -89.7849, 191.534, 0.0, -69.8026, 148.796, 0.0, -109.767, 234.272, 0.0, -67.2698, 249.822, 0.0, -55.011, 204.258, 0.0, -42.7523, 158.694, 0.0, -18.5474, 210.7, 0.0, -14.3875, 163.705, 0.0, -22.7074, 257.695, 0.0, 22.5453, 257.772, 0.0, 18.4809, 210.763, 0.0, 14.4166, 163.754, 0.0, 256.822, 264.163, 0.0, 296.476, 236.296, 0.0, 276.952, 212.586, 0.0, 276.952, 212.586, 0.0, 240.805, 244.919, 0.0, 256.822, 264.163, 0.0, 336.13, 208.429, 0.0, 313.099, 180.253, 0.0, 276.952, 212.586, 0.0, 276.952, 212.586, 0.0, 296.476, 236.296, 0.0, 336.13, 208.429, 0.0, 288.309, 152.686, 0.0, 255.898, 189.327, 0.0, 313.099, 180.253, 0.0, 223.486, 225.968, 0.0, 240.805, 244.919, 0.0, 285.635, 306.513, 0.0, 328.243, 283.496, 0.0, 313.087, 259.335, 0.0, 313.087, 259.335, 0.0, 271.643, 284.706, 0.0, 285.635, 306.513, 0.0, 370.852, 260.478, 0.0, 354.53, 233.964, 0.0, 313.087, 259.335, 0.0, 313.087, 259.335, 0.0, 328.243, 283.496, 0.0, 370.852, 260.478, 0.0, 336.13, 208.429, 0.0, 296.476, 236.296, 0.0, 354.53, 233.964, 0.0, 336.13, 208.429, 0.0, 256.822, 264.163, 0.0, 271.643, 284.706, 0.0, 296.476, 236.296, 0.0, 256.822, 264.163, 0.0, 311.134, 352.806, 0.0, 357.268, 338.992, 0.0, 343.405, 310.57, 0.0, 343.405, 310.57, 0.0, 299.162, 329.55, 0.0, 311.134, 352.806, 0.0, 403.403, 325.177, 0.0, 387.649, 291.589, 0.0, 343.405, 310.57, 0.0, 343.405, 310.57, 0.0, 357.268, 338.992, 0.0, 403.403, 325.177, 0.0, 370.852, 260.478, 0.0, 328.243, 283.496, 0.0, 387.649, 291.589, 0.0, 370.852, 260.478, 0.0, 285.635, 306.513, 0.0, 299.162, 329.55, 0.0, 328.243, 283.496, 0.0, 285.635, 306.513, 0.0, 328.173, 398.813, 0.0, 377.479, 395.259, 0.0, 368.527, 367.195, 0.0, 368.527, 367.195, 0.0, 320.46, 375.27, 0.0, 328.173, 398.813, 0.0, 426.784, 391.705, 0.0, 416.594, 359.12, 0.0, 368.527, 367.195, 0.0, 368.527, 367.195, 0.0, 377.479, 395.259, 0.0, 426.784, 391.705, 0.0, 403.403, 325.177, 0.0, 357.268, 338.992, 0.0, 416.594, 359.12, 0.0, 403.403, 325.177, 0.0, 311.134, 352.806, 0.0, 320.46, 375.27, 0.0, 357.268, 338.992, 0.0, 311.134, 352.806, 0.0, 341.169, 453.101, 0.0, 389.523, 451.215, 0.0, 384.421, 423.263, 0.0, 384.421, 423.263, 0.0, 335.304, 425.309, 0.0, 341.169, 453.101, 0.0, 437.877, 449.328, 0.0, 433.538, 421.218, 0.0, 384.421, 423.263, 0.0, 384.421, 423.263, 0.0, 389.523, 451.215, 0.0, 437.877, 449.328, 0.0, 426.784, 391.705, 0.0, 377.479, 395.259, 0.0, 433.538, 421.218, 0.0, 426.784, 391.705, 0.0, 328.173, 398.813, 0.0, 335.304, 425.309, 0.0, 377.479, 395.259, 0.0, 328.173, 398.813, 0.0, 347.768, 502.233, 0.0, 394.824, 501.411, 0.0, 392.954, 479.119, 0.0, 392.954, 479.119, 0.0, 345.086, 480.533, 0.0, 347.768, 502.233, 0.0, 441.88, 500.589, 0.0, 440.822, 477.705, 0.0, 392.954, 479.119, 0.0, 392.954, 479.119, 0.0, 394.824, 501.411, 0.0, 441.88, 500.589, 0.0, 437.877, 449.328, 0.0, 389.523, 451.215, 0.0, 440.822, 477.705, 0.0, 437.877, 449.328, 0.0, 341.169, 453.101, 0.0, 345.086, 480.533, 0.0, 389.523, 451.215, 0.0, 341.169, 453.101, 0.0, 352.384, 517.252, 0.0, 394.985, 517.267, 0.0, 395.241, 512.525, 0.0, 395.241, 512.525, 0.0, 349.927, 512.83, 0.0, 352.384, 517.252, 0.0, 437.585, 517.282, 0.0, 440.555, 512.22, 0.0, 395.241, 512.525, 0.0, 395.241, 512.525, 0.0, 394.985, 517.267, 0.0, 437.585, 517.282, 0.0, 441.88, 500.589, 0.0, 394.824, 501.411, 0.0, 440.555, 512.22, 0.0, 441.88, 500.589, 0.0, 347.768, 502.233, 0.0, 349.927, 512.83, 0.0, 394.824, 501.411, 0.0, 347.768, 502.233, 0.0, 360.098, 522.975, 0.0, 394.737, 522.834, 0.0, 394.834, 520.442, 0.0, 394.834, 520.442, 0.0, 355.961, 520.425, 0.0, 360.098, 522.975, 0.0, 429.375, 522.693, 0.0, 433.707, 520.459, 0.0, 394.834, 520.442, 0.0, 394.834, 520.442, 0.0, 394.737, 522.834, 0.0, 429.375, 522.693, 0.0, 437.585, 517.282, 0.0, 394.985, 517.267, 0.0, 433.707, 520.459, 0.0, 437.585, 517.282, 0.0, 355.961, 520.425, 0.0, 394.834, 520.442, 0.0, 394.985, 517.267, 0.0, 352.384, 517.252, 0.0, 185.332, 186.28, 0.0, 204.761, 206.303, 0.0, 234.697, 167.64, 0.0, 213.424, 146.739, 0.0, 264.633, 128.977, 0.0, 241.515, 107.197, 0.0, -255.099, -268.612, 0.0, -294.753, -240.745, 0.0, -275.229, -217.035, 0.0, -275.229, -217.035, 0.0, -239.082, -249.368, 0.0, -255.099, -268.612, 0.0, -334.408, -212.878, 0.0, -311.376, -184.702, 0.0, -275.229, -217.035, 0.0, -275.229, -217.035, 0.0, -294.753, -240.745, 0.0, -334.408, -212.878, 0.0, -286.56, -157.158, 0.0, -254.149, -193.771, 0.0, -311.376, -184.702, 0.0, -221.739, -230.385, 0.0, -239.082, -249.368, 0.0, -283.912, -310.962, 0.0, -326.521, -287.944, 0.0, -311.364, -263.784, 0.0, -311.364, -263.784, 0.0, -269.92, -289.154, 0.0, -283.912, -310.962, 0.0, -369.129, -264.927, 0.0, -352.807, -238.413, 0.0, -311.364, -263.784, 0.0, -311.364, -263.784, 0.0, -326.521, -287.944, 0.0, -369.129, -264.927, 0.0, -334.408, -212.878, 0.0, -294.753, -240.745, 0.0, -352.807, -238.413, 0.0, -334.408, -212.878, 0.0, -255.099, -268.612, 0.0, -269.92, -289.154, 0.0, -294.753, -240.745, 0.0, -255.099, -268.612, 0.0, -309.411, -357.255, 0.0, -355.546, -343.44, 0.0, -341.683, -315.018, 0.0, -341.683, -315.018, 0.0, -297.439, -333.999, 0.0, -309.411, -357.255, 0.0, -401.681, -329.626, 0.0, -385.927, -296.038, 0.0, -341.683, -315.018, 0.0, -341.683, -315.018, 0.0, -355.546, -343.44, 0.0, -401.681, -329.626, 0.0, -369.129, -264.927, 0.0, -326.521, -287.944, 0.0, -385.927, -296.038, 0.0, -369.129, -264.927, 0.0, -283.912, -310.962, 0.0, -297.439, -333.999, 0.0, -326.521, -287.944, 0.0, -283.912, -310.962, 0.0, -326.45, -403.262, 0.0, -375.756, -399.708, 0.0, -366.804, -371.644, 0.0, -366.804, -371.644, 0.0, -318.737, -379.718, 0.0, -326.45, -403.262, 0.0, -425.061, -396.154, 0.0, -414.871, -363.569, 0.0, -366.804, -371.644, 0.0, -366.804, -371.644, 0.0, -375.756, -399.708, 0.0, -425.061, -396.154, 0.0, -401.681, -329.626, 0.0, -355.546, -343.44, 0.0, -414.871, -363.569, 0.0, -401.681, -329.626, 0.0, -309.411, -357.255, 0.0, -318.737, -379.718, 0.0, -355.546, -343.44, 0.0, -309.411, -357.255, 0.0, -339.446, -457.55, 0.0, -387.8, -455.663, 0.0, -382.698, -427.712, 0.0, -382.698, -427.712, 0.0, -333.581, -429.758, 0.0, -339.446, -457.55, 0.0, -436.154, -453.776, 0.0, -431.815, -425.666, 0.0, -382.698, -427.712, 0.0, -382.698, -427.712, 0.0, -387.8, -455.663, 0.0, -436.154, -453.776, 0.0, -425.061, -396.154, 0.0, -375.756, -399.708, 0.0, -431.815, -425.666, 0.0, -425.061, -396.154, 0.0, -326.45, -403.262, 0.0, -333.581, -429.758, 0.0, -375.756, -399.708, 0.0, -326.45, -403.262, 0.0, -346.045, -506.682, 0.0, -393.101, -505.86, 0.0, -391.232, -483.568, 0.0, -391.232, -483.568, 0.0, -343.363, -484.982, 0.0, -346.045, -506.682, 0.0, -440.157, -505.037, 0.0, -439.1, -482.153, 0.0, -391.232, -483.568, 0.0, -391.232, -483.568, 0.0, -393.101, -505.86, 0.0, -440.157, -505.037, 0.0, -436.154, -453.776, 0.0, -387.8, -455.663, 0.0, -439.1, -482.153, 0.0, -436.154, -453.776, 0.0, -339.446, -457.55, 0.0, -343.363, -484.982, 0.0, -387.8, -455.663, 0.0, -339.446, -457.55, 0.0, -350.661, -521.701, 0.0, -393.262, -521.716, 0.0, -393.518, -516.974, 0.0, -393.518, -516.974, 0.0, -348.204, -517.279, 0.0, -350.661, -521.701, 0.0, -435.862, -521.731, 0.0, -438.832, -516.669, 0.0, -393.518, -516.974, 0.0, -393.518, -516.974, 0.0, -393.262, -521.716, 0.0, -435.862, -521.731, 0.0, -440.157, -505.037, 0.0, -393.101, -505.86, 0.0, -438.832, -516.669, 0.0, -440.157, -505.037, 0.0, -346.045, -506.682, 0.0, -348.204, -517.279, 0.0, -393.101, -505.86, 0.0, -346.045, -506.682, 0.0, -358.375, -527.424, 0.0, -393.014, -527.283, 0.0, -393.111, -524.891, 0.0, -393.111, -524.891, 0.0, -354.238, -524.874, 0.0, -358.375, -527.424, 0.0, -427.653, -527.142, 0.0, -431.985, -524.908, 0.0, -393.111, -524.891, 0.0, -393.111, -524.891, 0.0, -393.014, -527.283, 0.0, -427.653, -527.142, 0.0, -435.862, -521.731, 0.0, -393.262, -521.716, 0.0, -431.985, -524.908, 0.0, -435.862, -521.731, 0.0, -354.238, -524.874, 0.0, -393.111, -524.891, 0.0, -393.262, -521.716, 0.0, -350.661, -521.701, 0.0, -183.41, -190.469, 0.0, -202.939, -210.621, 0.0, -232.873, -172.071, 0.0, -211.498, -151.152, 0.0, -262.807, -133.52, 0.0, -239.586, -111.835, 0.0];
static CABLES_LOGO_INDICES: [u32; 864] = [0, 1, 2, 2, 3, 0, 2, 1, 4, 4, 5, 2, 6, 7, 2, 2, 5, 6, 8, 3, 2, 2, 7, 8, 6, 11, 9, 9, 7, 6, 8, 7, 9, 9, 10, 8, 12, 13, 9, 9, 11, 12, 14, 10, 9, 9, 13, 14, 12, 17, 15, 15, 13, 12, 14, 13, 15, 15, 16, 14, 18, 19, 15, 15, 17, 18, 20, 16, 15, 15, 19, 20, 18, 23, 21, 21, 19, 18, 20, 19, 21, 21, 22, 20, 24, 25, 21, 21, 23, 24, 26, 22, 21, 21, 25, 26, 24, 29, 27, 27, 25, 24, 26, 25, 27, 27, 28, 26, 30, 31, 27, 27, 29, 30, 32, 28, 27, 27, 31, 32, 30, 35, 33, 33, 31, 30, 32, 31, 33, 33, 34, 32, 36, 37, 33, 33, 35, 36, 38, 34, 33, 33, 37, 38, 36, 41, 39, 39, 37, 36, 38, 37, 39, 39, 40, 38, 42, 43, 39, 39, 41, 42, 44, 40, 39, 39, 43, 44, 42, 47, 45, 45, 43, 42, 44, 43, 45, 45, 46, 44, 48, 49, 45, 45, 47, 48, 50, 46, 45, 45, 49, 50, 48, 53, 51, 51, 49, 48, 50, 49, 51, 51, 52, 50, 54, 55, 51, 51, 53, 54, 56, 52, 51, 51, 55, 56, 54, 59, 57, 57, 55, 54, 56, 55, 57, 57, 58, 56, 60, 61, 57, 57, 59, 60, 62, 58, 57, 57, 61, 62, 60, 65, 63, 63, 61, 60, 62, 61, 63, 63, 64, 62, 66, 67, 63, 63, 65, 66, 68, 64, 63, 63, 67, 68, 66, 71, 69, 69, 67, 66, 68, 67, 69, 69, 70, 68, 72, 73, 69, 69, 71, 72, 74, 70, 69, 69, 73, 74, 72, 77, 75, 75, 73, 72, 74, 73, 75, 75, 76, 74, 78, 79, 75, 75, 77, 78, 80, 76, 75, 75, 79, 80, 78, 83, 81, 81, 79, 78, 80, 79, 81, 81, 82, 80, 84, 85, 81, 81, 83, 84, 86, 82, 81, 81, 85, 86, 84, 89, 87, 87, 85, 84, 86, 85, 87, 87, 88, 86, 90, 91, 87, 87, 89, 90, 92, 88, 87, 87, 91, 92, 90, 95, 93, 93, 91, 90, 92, 91, 93, 93, 94, 92, 96, 97, 93, 93, 95, 96, 98, 94, 93, 93, 97, 98, 96, 101, 99, 99, 97, 96, 98, 97, 99, 99, 100, 98, 102, 103, 99, 99, 101, 102, 104, 100, 99, 99, 103, 104, 102, 107, 105, 105, 103, 102, 104, 103, 105, 105, 106, 104, 108, 109, 105, 105, 107, 108, 110, 106, 105, 105, 109, 110, 111, 112, 113, 123, 124, 113, 113, 125, 123, 126, 127, 113, 113, 124, 126, 123, 272, 270, 270, 124, 123, 126, 124, 270, 270, 269, 126, 268, 269, 270, 270, 271, 268, 273, 271, 270, 270, 272, 273, 114, 115, 116, 117, 118, 119, 120, 121, 122, 128, 129, 130, 130, 142, 143, 131, 132, 133, 140, 141, 131, 134, 135, 136, 136, 146, 147, 137, 138, 139, 144, 145, 137, 148, 149, 150, 150, 162, 163, 151, 152, 153, 160, 161, 151, 154, 155, 156, 156, 166, 167, 157, 158, 159, 164, 165, 157, 168, 169, 170, 170, 182, 183, 171, 172, 173, 180, 181, 171, 174, 175, 176, 176, 186, 187, 177, 178, 179, 184, 185, 177, 188, 189, 190, 190, 202, 203, 191, 192, 193, 200, 201, 191, 194, 195, 196, 196, 206, 207, 197, 198, 199, 204, 205, 197, 208, 209, 210, 210, 222, 223, 211, 212, 213, 220, 221, 211, 214, 215, 216, 216, 226, 227, 217, 218, 219, 224, 225, 217, 228, 229, 230, 228, 264, 250, 230, 242, 243, 248, 249, 250, 250, 262, 263, 231, 232, 233, 240, 241, 231, 234, 235, 236, 236, 246, 247, 237, 238, 239, 244, 245, 237, 251, 252, 253, 260, 261, 251, 254, 255, 256, 257, 258, 259, 265, 266, 267, 274, 275, 276, 286, 287, 276, 276, 288, 286, 289, 290, 276, 276, 287, 289, 286, 435, 433, 433, 287, 286, 289, 287, 433, 433, 432, 289, 431, 432, 433, 433, 434, 431, 436, 434, 433, 433, 435, 436, 277, 278, 279, 280, 281, 282, 283, 284, 285, 291, 292, 293, 293, 305, 306, 294, 295, 296, 303, 304, 294, 297, 298, 299, 299, 309, 310, 300, 301, 302, 307, 308, 300, 311, 312, 313, 313, 325, 326, 314, 315, 316, 323, 324, 314, 317, 318, 319, 319, 329, 330, 320, 321, 322, 327, 328, 320, 331, 332, 333, 333, 345, 346, 334, 335, 336, 343, 344, 334, 337, 338, 339, 339, 349, 350, 340, 341, 342, 347, 348, 340, 351, 352, 353, 353, 365, 366, 354, 355, 356, 363, 364, 354, 357, 358, 359, 359, 369, 370, 360, 361, 362, 367, 368, 360, 371, 372, 373, 373, 385, 386, 374, 375, 376, 383, 384, 374, 377, 378, 379, 379, 389, 390, 380, 381, 382, 387, 388, 380, 391, 392, 393, 391, 427, 413, 393, 405, 406, 411, 412, 413, 413, 425, 426, 394, 395, 396, 403, 404, 394, 397, 398, 399, 399, 409, 410, 400, 401, 402, 407, 408, 400, 414, 415, 416, 423, 424, 414, 417, 418, 419, 420, 421, 422, 428, 429, 430];

// --- gl3 ---
const GL3_LINES: u32 = 0x0001;

// Ops.Gl.Meshes.Line ------------------------------------------------------------------------------

struct Line {
    coords: [PortId; 6],
    next: PortId,
    out_arr: PortId,
    /// geom.vertices; JS initialises z2 from x2 (sic), onChange fixes it
    verts: [f32; 6],
    /// the Array output: only updated by onChange, starts at zeros
    arr: [f64; 6],
    mesh: Option<Mesh>,
    changed: bool,
}

pub fn line(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let coords = [
        b.in_float("X 1", 0.0), b.in_float("Y 1", 0.0), b.in_float("Z 1", 0.0),
        b.in_float("X 2", 1.0), b.in_float("Y 2", 1.0), b.in_float("Z 2", 1.0),
    ];
    let next = b.out_trigger("Next");
    let out_arr = b.out_array("Array");
    let v = |i: usize| b.e.num(coords[i]) as f32;
    let verts = [v(0), v(1), v(2), v(3), v(4), v(3)];
    Box::new(Line { coords, next, out_arr, verts, arr: [0.0; 6], mesh: None, changed: true })
}

impl Op for Line {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if let Some(i) = self.coords.iter().position(|&c| c == p) {
            let v = e.num(p);
            self.arr[i] = v;
            self.verts[i] = v as f32;
            self.changed = true;
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.changed {
            let g = Geometry { vertices: self.verts.to_vec(), ..Default::default() };
            rebuild_mesh(e, &mut self.mesh, &g);
            if let Some(m) = &mut self.mesh {
                m.prim = Some(GL3_LINES);
            }
            e.set(self.out_arr, Value::Arr(Rc::new(self.arr.to_vec())));
            self.changed = false;
        }
        if let Some(mesh) = &self.mesh {
            e.cgl.draw(mesh);
        }
        e.trigger(self.next);
    }
}

// Ops.Gl.Meshes.LinesArray ------------------------------------------------------------------------

struct LinesArray {
    size: [PortId; 2],
    log: PortId,
    pivot: [PortId; 2],
    grid: [PortId; 2], // num columns, num rows
    axis: PortId,
    trigger: PortId,
    mesh: Option<Mesh>,
    dirty: bool,
}

pub fn lines_array(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let size = [b.in_float("width", 10.0), b.in_float("height", 1.0)];
    let log = b.in_bool("Logarithmic", false);
    let pivot = [b.in_string("pivot x", "center"), b.in_string("pivot y", "center")];
    let grid = [b.in_float("num columns", 10.0), b.in_float("num rows", 10.0)];
    let axis = b.in_string("axis", "xy");
    let trigger = b.out_trigger("trigger");
    // "Point Arrays" (array of per-row point arrays) is not carried: no native op consumes it yet
    b.out_array("Point Arrays");
    Box::new(LinesArray { size, log, pivot, grid, axis, trigger, mesh: None, dirty: true })
}

impl LinesArray {
    fn rebuild(&mut self, e: &mut Engine) {
        self.dirty = false;
        let (w, h) = (e.num(self.size[0]), e.num(self.size[1]));
        let x = match e.get(self.pivot[0]).as_str().as_str() { "right" => -w / 2.0, "left" => w / 2.0, _ => 0.0 };
        let y = match e.get(self.pivot[1]).as_str().as_str() { "top" => -h / 2.0, "bottom" => h / 2.0, _ => 0.0 };
        let num_cols = e.limit("LinesArray columns", e.num(self.grid[0]).trunc(), MAX_CELLS);
        let num_rows = e.limit("LinesArray rows", e.num(self.grid[1]).trunc(), (MAX_CELLS / num_cols.max(1.0)).floor());
        let (step_col, step_row) = (w / num_cols, h / num_rows);
        let do_log = e.bool(self.log);
        let xz = e.get(self.axis).as_str() == "xz";
        let min = (1.0 / num_rows).ln();
        let mut g = Geometry::default();
        let mut count = 0u32;
        let (nr, nc) = (num_rows.max(-1.0) as i64, num_cols.max(-1.0) as i64);
        for r in (0..=nr).rev() {
            let mut last: Option<([f64; 3], [f64; 2])> = None;
            for c in (0..=nc).rev() {
                let (r, c) = (r as f64, c as f64);
                let vx = c * step_col - w / 2.0 + x;
                let mut vy = if do_log { ((r / num_rows).ln() / min) * h - h / 2.0 + y } else { r * step_row - h / 2.0 + y };
                let tx = c / num_cols;
                let ty = if do_log { (r / num_rows).ln() / min } else { 1.0 - r / num_rows };
                let mut vz = 0.0;
                if xz {
                    vz = vy;
                    vy = 0.0;
                }
                if let Some((lv, lt)) = last {
                    g.vertices.extend([lv[0] as f32, lv[1] as f32, lv[2] as f32, vx as f32, vy as f32, vz as f32]);
                    g.tex_coords.extend([lt[0] as f32, lt[1] as f32, tx as f32, ty as f32]);
                    g.indices.extend([count, count + 1]);
                    count += 2;
                }
                last = Some(([vx, vy, vz], [tx, ty]));
            }
        }
        rebuild_mesh(e, &mut self.mesh, &g);
        if let Some(m) = &mut self.mesh {
            m.prim = Some(GL3_LINES);
        }
    }
}

impl Op for LinesArray {
    fn changed(&mut self, _e: &mut Engine, _p: PortId) {
        // JS rebuilds 60ms later (setTimeout); here on the next render
        self.dirty = true;
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.dirty {
            self.rebuild(e);
        }
        if let Some(mesh) = &self.mesh {
            e.cgl.draw(mesh);
        }
        e.trigger(self.trigger);
    }
}

// Ops.Gl.Meshes.Grid ---------------------------------------------------------------------------------

struct Grid {
    num: PortId,
    spacing: PortId,
    center: PortId,
    axis: PortId,
    next: PortId,
    mesh: Option<Mesh>,
}

pub fn grid(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let num = b.in_float("Num", 10.0);
    let spacing = b.in_float("Spacing", 1.0);
    let center = b.in_bool("Center", true);
    let axis = b.in_string("Axis", "XY");
    Box::new(Grid { num, spacing, center, axis, next: b.out_trigger("Next"), mesh: None })
}

impl Grid {
    /// init(): lines as vertex pairs (no indices), drawn with the shader's primitive set to LINES
    fn init(&mut self, e: &mut Engine) {
        let space = e.num(self.spacing);
        let num = e.limit("Grid", e.num(self.num).floor(), MAX_CELLS);
        let l = space * num / 2.0;
        let xy = e.get(self.axis).as_str() == "XY";
        let mut v: Vec<f64> = vec![];
        let mut i = -num / 2.0;
        while i < num / 2.0 + 1.0 {
            let s = i * space;
            if xy {
                v.extend([-l, s, 0.0, l, s, 0.0, s, -l, 0.0, s, l, 0.0]);
            } else {
                v.extend([-l, 0.0, s, l, 0.0, s, s, 0.0, -l, s, 0.0, l]);
            }
            i += 1.0;
        }
        if !e.bool(self.center) {
            for k in (0..v.len()).step_by(3) {
                v[k] += l;
                v[k + 1] += l;
            }
        }
        let n = v.len() / 3;
        let g = Geometry { vertices: v.iter().map(|x| *x as f32).collect(), tex_coords: vec![0.0; n * 2], normals: vec![0.0; n * 3], ..Default::default() };
        self.mesh = Some(Mesh::new(&e.cgl.gl, &g));
        e.cgl.state.vao = 0;
    }
}

impl Op for Grid {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if [self.num, self.spacing, self.center, self.axis].contains(&p) {
            if let Some(mut m) = self.mesh.take() {
                m.dispose(&e.cgl.gl);
            }
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.mesh.is_none() {
            self.init(e);
        }
        let sid = e.cgl.current_shader();
        let prim = e.cgl.shaders[sid].prim;
        e.cgl.shaders[sid].prim = Some(GL3_LINES);
        if let Some(mesh) = &self.mesh {
            e.cgl.draw(mesh);
        }
        e.cgl.shaders[sid].prim = prim;
        e.trigger(self.next);
    }
}
