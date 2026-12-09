//! Mesh ops. Geometry is built exactly like the JavaScript ops (same vertex order and
//! texture coordinates) so shaders that use texCoord or the vertex index see the same input.

use crate::cgl::{Geometry, Mesh};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::glm::DEG2RAD;

fn rebuild_mesh(e: &mut Engine, mesh: &mut Option<Mesh>, g: &Geometry) {
    if let Some(mut m) = mesh.take() {
        m.dispose(&e.cgl.gl);
    }
    if !g.vertices.is_empty() {
        *mesh = Some(Mesh::new(&e.cgl.gl, g));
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
        let rows = e.num(self.grid[1]).round().max(1.0) as usize;
        let cols = e.num(self.grid[0]).round().max(1.0) as usize;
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
    mesh: Option<Mesh>,
    dirty: bool,
}

pub fn circle_v4(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    Box::new(CircleV4 {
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
        mesh: {
            b.out_object("geometry");
            None
        },
        dirty: true,
    })
}

impl CircleV4 {
    fn calc(&mut self, e: &mut Engine) -> Result<(), String> {
        if e.bool(self.spline) {
            return Err("Circle_v4: Spline mode not implemented".into());
        }
        let segs = e.num(self.segments).floor().max(3.0);
        let radius = e.num(self.radius);
        let inner = e.num(self.inner);
        let perc = e.num(self.percent).max(0.0);
        let round = e.get(self.mapping).as_str() == "round";
        let mut faces: Vec<[f32; 3]> = vec![];
        let mut tc: Vec<f32> = vec![];
        let (mut normals, mut tangents, mut bitangents) = (vec![], vec![], vec![]);
        let (mut old_x, mut old_y) = (0.0f64, 0.0f64);
        let (mut old_tx, mut old_ty) = (0.0f64, 0.0f64);
        let mut g;
        if inner <= 0.0 {
            let mut i = 0.0;
            while i <= segs * perc {
                let rad = (360.0 / segs) * i * DEG2RAD;
                let (x, y) = (rad.cos() * radius, rad.sin() * radius);
                let (tx, ty, tix, tiy) = if round {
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
            while i <= segs * perc {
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
                if i > 0.0 && emit {
                    faces.extend([[xi, yi, 0.0], [old_x, old_y, 0.0], [x, y, 0.0]].map(|v| v.map(|c| c as f32)));
                    faces.extend([[old_xi, old_yi, 0.0], [old_x, old_y, 0.0], [xi, yi, 0.0]].map(|v| v.map(|c| c as f32)));
                    if round {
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
