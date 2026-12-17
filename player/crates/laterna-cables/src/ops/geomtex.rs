//! Geometry in float textures: Ops.Gl.Meshes.GeometryToTexture_v3 writes one vertex attribute
//! per pixel (as POINTS into a float framebuffer), Ops.Gl.Meshes.PointCloudFromTexture draws a
//! point per texel whose vertex shader reads its position from such a texture.

use super::framebuffer::Framebuffer2;
use crate::cgl::{attribute_slot, Geometry, Mesh, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::glm;
use crate::shadermod::{ModuleDef, ShaderModifier};
use crate::texture::{Filter, PixelFormat, Wrap};
use std::rc::Rc;

fn geometry(e: &Engine, p: PortId) -> Option<Rc<Geometry>> {
    match e.get(p) {
        Value::Obj(o) => o.clone().downcast::<Geometry>().ok(),
        _ => None,
    }
}

fn drop_mesh(e: &mut Engine, mesh: &mut Option<Mesh>) {
    if let Some(mut m) = mesh.take() {
        m.dispose(&e.cgl.gl);
    }
}

// Ops.Gl.Meshes.GeometryToTexture_v3 ----------------------------------------------------------

struct GeometryToTextureV3 {
    geom: PortId,
    update_always: PortId,
    order: PortId,
    attrib: PortId,
    resize: PortId,
    resize_new_size: PortId,
    size_mode: PortId,
    width: PortId,
    filter: PortId,
    wrap: PortId,
    pixel_format: PortId,
    tex_color: PortId,
    next: PortId,
    out_num_verts: PortId,
    out_tex: PortId,
    modifier: ShaderModifier,
    fb: Option<Framebuffer2>,
    /// the POINTS mesh and the geometry it was built from (mesh.setGeom(geo.copy()))
    mesh: Option<Mesh>,
    mesh_geom: Option<Rc<Geometry>>,
    first_time: bool,
    needs_update: bool,
    need_init_fb: bool,
    got_bounds: bool,
    size: i32,
}

pub fn geometry_to_texture_v3(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let mut op = GeometryToTextureV3 {
        geom: b.in_object("Geometry"),
        update_always: b.in_bool("Continously Update", true),
        order: b.in_string("Order", "Sequential"),
        attrib: b.in_string("Content", "Vertex Pos"),
        resize: b.in_string("Resize", "None"),
        resize_new_size: b.in_float("New Size", 1.0),
        size_mode: b.in_string("Size", "Auto"),
        width: b.in_float("Tex Width", 256.0),
        filter: b.in_string("filter", "nearest"),
        wrap: b.in_string("wrap", "clamp to edge"),
        pixel_format: b.in_string("Pixel Format", "RGBA 32bit float"),
        tex_color: b.in_texture("Color Texture"),
        next: b.out_trigger("Next"),
        out_num_verts: b.out_number("Total Vertices"),
        out_tex: b.out_texture("Texture"),
        modifier: ShaderModifier::new(),
        fb: None,
        mesh: None,
        mesh_geom: None,
        first_time: true,
        needs_update: true,
        need_init_fb: true,
        got_bounds: false,
        size: 0,
    };
    let m = &mut op.modifier;
    m.add_module(ModuleDef {
        title: "vert_Ops.Gl.Meshes.GeometryToTexture_v3".into(),
        name: "MODULE_VERTEX_POSITION",
        priority: 200,
        src_head_vert: include_str!("../../shaders/ops/Ops.Gl.Meshes.GeometryToTexture_v3/att_vertpos_head.vert").into(),
        src_body_vert: include_str!("../../shaders/ops/Ops.Gl.Meshes.GeometryToTexture_v3/att_vertpos.vert").into(),
        ..Default::default()
    });
    m.add_module(ModuleDef {
        title: "Ops.Gl.Meshes.GeometryToTexture_v3".into(),
        name: "MODULE_COLOR",
        src_head_frag: "IN vec3 MOD_pos;".into(),
        src_body_frag: include_str!("../../shaders/ops/Ops.Gl.Meshes.GeometryToTexture_v3/att_fragpos.frag").into(),
        ..Default::default()
    });
    m.add_uniform(Stage::Vert, "MOD_mul", UniformValue::F1(1.0));
    m.add_uniform(Stage::Vert, "MOD_texSize", UniformValue::F1(0.0));
    m.add_uniform(Stage::Vert, "MOD_texColor", UniformValue::Tex(0));
    op.update_attrib(b.e);
    Box::new(op)
}

impl GeometryToTextureV3 {
    fn update_attrib(&mut self, e: &Engine) {
        let a = e.get(self.attrib).as_str();
        let m = &mut self.modifier;
        m.toggle_define("MOD_ATTRIB_POS", a == "Vertex Pos");
        m.toggle_define("MOD_ATTRIB_TC", a == "TexCoords");
        m.toggle_define("MOD_ATTRIB_NORMAL", a == "Normals");
        m.toggle_define("MOD_ATTRIB_TEXTURECOLOR", a == "Texture Color");
        m.toggle_define("MOD_ATTRIB_VERTCOLS", a == "Vertex Colors");
        self.needs_update = true;
    }

    fn reset(&mut self) {
        self.needs_update = true;
        self.got_bounds = false;
    }

    /// updateRescale: MOD_mul = New Size / bounds._maxAxis (the raw field: 0 for flat-in-every-axis)
    fn update_rescale(&mut self, e: &mut Engine) {
        self.got_bounds = false;
        self.modifier.set_uniform(&mut e.cgl, "MOD_mul", UniformValue::F1(1.0));
        if e.get(self.resize).as_str() == "Rescale" {
            let Some(g) = geometry(e, self.geom) else {
                self.reset();
                return;
            };
            let max_axis = max_axis(&g);
            let mul = e.num(self.resize_new_size) / max_axis;
            self.modifier.set_uniform(&mut e.cgl, "MOD_mul", UniformValue::F1(mul as f32));
        }
        self.got_bounds = true;
    }

    fn update_size(&mut self, e: &Engine) {
        let old = self.size;
        let mut size = e.num(self.width);
        let auto = e.get(self.size_mode).as_str() == "Auto";
        let geo = geometry(e, self.geom);
        if auto && geo.is_none() {
            self.size = -1;
            return;
        }
        if auto {
            if let Some(g) = &geo {
                size = ((g.vertices.len() as f64) / 3.0).sqrt().ceil();
            }
        }
        // Math.ceil(Math.max(1, size)); NaN stays NaN in JS, which makes the size check fail
        let s = if size.is_nan() { 0 } else { size.max(1.0).ceil() as i32 };
        self.size = s;
        if old != self.size {
            self.needs_update = true;
        }
    }

    fn init_fb(&mut self, e: &mut Engine) {
        self.fb = None;
        if self.size < 1 {
            let empty = e.cgl.empty_texture();
            e.set_texture(self.out_tex, Some(empty));
            return;
        }
        let filter = if e.get(self.filter).as_str() == "linear" { Filter::Linear } else { Filter::Nearest };
        let wrap = match e.get(self.wrap).as_str().as_str() {
            "repeat" => Wrap::Repeat,
            "mirrored repeat" => Wrap::MirroredRepeat,
            _ => Wrap::ClampToEdge,
        };
        let format = PixelFormat::from_str(&e.get(self.pixel_format).as_str());
        self.fb = Some(Framebuffer2::new(&e.cgl.gl, self.size, self.size, format, 0, filter, wrap, true, true));
        self.need_init_fb = false;
        self.needs_update = true;
    }

    fn render(&mut self, e: &mut Engine) {
        self.first_time = false;
        let size = self.size;
        let Some(fb) = self.fb.take() else { return };
        fb.render_start(e);
        let cgl = &mut e.cgl;
        cgl.push_p_matrix();
        cgl.set_projection(glm::identity());
        cgl.push_view_matrix();
        cgl.set_view(glm::identity());
        cgl.push_model_matrix();
        cgl.m_matrix = glm::identity();
        // cgl.setViewPort(0, 0, size, size): fb.renderStart already set this viewport
        cgl.set_projection(glm::ortho(0.0, size as f64, 0.0, size as f64, -1.0, 100.0));

        self.modifier.bind(&mut e.cgl);
        if !self.got_bounds {
            self.update_rescale(e);
        }
        self.modifier.set_uniform(&mut e.cgl, "MOD_texSize", UniformValue::F1(size as f32));
        if let Some(mesh) = &self.mesh {
            e.cgl.draw(mesh);
        }
        self.modifier.unbind(&mut e.cgl);

        e.cgl.pop_p_matrix();
        e.cgl.pop_model_matrix();
        e.cgl.pop_view_matrix();
        fb.render_end(e);
        let color = fb.color.clone();
        self.fb = Some(fb);
        e.set_texture(self.out_tex, Some(color));
    }
}

/// BoundingBox(geom)._maxAxis
fn max_axis(g: &Geometry) -> f64 {
    let mut first = true;
    let (mut min, mut max) = ([0.0f64; 3], [0.0f64; 3]);
    for v in g.vertices.chunks_exact(3) {
        let p = [v[0] as f64, v[1] as f64, v[2] as f64];
        // applyPos skips non-numeric and +-MAX_VALUE positions
        if p.iter().any(|x| !x.is_finite() || x.abs() == f64::MAX) {
            continue;
        }
        if first {
            min = p;
            max = p;
            first = false;
            continue;
        }
        for k in 0..3 {
            min[k] = min[k].min(p[k]);
            max[k] = max[k].max(p[k]);
        }
    }
    if first {
        return 0.0;
    }
    (max[2] - min[2]).max((max[0] - min[0]).max(max[1] - min[1]))
}

impl Op for GeometryToTextureV3 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.pixel_format || p == self.filter || p == self.wrap {
            self.need_init_fb = true;
            self.needs_update = true;
        } else if p == self.width || p == self.size_mode {
            self.update_size(e);
        } else if p == self.attrib {
            self.update_attrib(e);
        } else if p == self.resize || p == self.resize_new_size || p == self.tex_color || p == self.geom {
            self.reset();
        } else if p == self.order {
            self.needs_update = true;
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        self.update_size(e);
        if self.fb.is_none() || self.need_init_fb {
            self.init_fb(e);
        }
        if !self.needs_update && !e.bool(self.update_always) {
            return e.trigger(self.next);
        }
        let Some(geo) = geometry(e, self.geom) else { return e.trigger(self.next) };
        if self.size < 1 {
            self.needs_update = true;
            return;
        }
        if let Some(fb) = &mut self.fb {
            if fb.width != self.size {
                fb.set_size(self.size, self.size);
            }
        }
        // mesh.setGeom(geo.copy()): the same buffers as long as the geometry object is the same
        if !self.mesh_geom.as_ref().is_some_and(|g| Rc::ptr_eq(g, &geo)) {
            // `if (!mesh) mesh = new CGL.Mesh(cgl, new CGL.Geometry("geom2tex"))`, then mesh.setGeom(g)
            let first = self.mesh.is_none();
            drop_mesh(e, &mut self.mesh);
            let mut mesh = if first { Mesh::new(&e.cgl.gl, &geo) } else { Mesh::with_geom(&e.cgl.gl, &geo) };
            e.cgl.state.vao = 0;
            mesh.prim = Some(crate::gl::POINTS);
            self.mesh = Some(mesh);
            self.mesh_geom = Some(geo.clone());
        }
        let num = geo.vertices.len() / 3;
        let mut nums: Vec<f32> = (0..num).map(|i| i as f32).collect();
        let order = e.get(self.order).as_str();
        let v = &geo.vertices;
        match order.as_str() {
            "Random" => {
                // shuffleArray: Math.seededRandom, from the end
                let mut i = nums.len().saturating_sub(1);
                while i > 0 {
                    let j = (e.seeded_random() * (i + 1) as f64).floor() as usize;
                    nums.swap(i, j);
                    i -= 1;
                }
            }
            "Vertex X" | "Vertex Y" | "Vertex Z" => {
                let k = match order.as_str() {
                    "Vertex X" => 0,
                    "Vertex Y" => 1,
                    _ => 2,
                };
                // TypedArray.prototype.sort with a comparator: stable, NaN results count as equal
                nums.sort_by(|a, b| {
                    let d = v[*a as usize * 3 + k] as f64 - v[*b as usize * 3 + k] as f64;
                    d.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
                });
            }
            _ => {}
        }
        // mesh._setVertexNumbers(vertNums)
        if let Some(mesh) = &mut self.mesh {
            mesh.set_vertex_attribute(&e.cgl.gl, attribute_slot("attrVertIndex").unwrap(), &nums, 1);
            e.cgl.state.vao = 0;
        }
        e.set_num(self.out_num_verts, num as f64);

        let effect = e.cgl.current_effect.clone();
        if effect.is_some() {
            e.cgl.effect_end();
        }
        if let Some(t) = e.texture(self.tex_color) {
            self.modifier.push_texture("MOD_texColor", t);
        }
        if self.first_time {
            self.render(e); // "first time needs 2x render"
        }
        self.render(e);
        if let Some(fx) = effect {
            let target = fx.borrow().current_target();
            e.cgl.effect_begin(target.width, target.height);
        }
        self.needs_update = false;
        e.trigger(self.next);
    }
}

// Ops.Gl.Meshes.PointCloudFromTexture ---------------------------------------------------------

struct PointCloudFromTexture {
    num: PortId,
    axis: PortId,
    tex: PortId,
    tex_ps: PortId,
    norm: PortId,
    ignore_alpha0: PortId,
    trigger: PortId,
    out_num_points: PortId,
    modifier: ShaderModifier,
    mesh: Option<Mesh>,
    num_verts: usize,
    current_num: usize,
    needs_mesh_setup: bool,
}

pub fn point_cloud_from_texture(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let num = b.in_float("Num Points", 0.0);
    let axis = b.in_string("Axis", "XYZ");
    let tex = b.in_texture("Texture");
    let tex_ps = b.in_texture("Point Size");
    let norm = b.in_bool("Normalize", false);
    b.in_bool("Remove Point at 0", false);
    let ignore_alpha0 = b.in_bool("Ignore Alpha 0", true);
    let mut op = PointCloudFromTexture {
        num,
        axis,
        tex,
        tex_ps,
        norm,
        ignore_alpha0,
        trigger: b.out_trigger("Trigger"),
        out_num_points: b.out_number("Total Points"),
        modifier: ShaderModifier::new(),
        mesh: None,
        num_verts: 0,
        current_num: 0,
        needs_mesh_setup: true,
    };
    let m = &mut op.modifier;
    m.add_module(ModuleDef {
        title: "Ops.Gl.Meshes.PointCloudFromTexture".into(),
        name: "MODULE_VERTEX_POSITION",
        priority: -10,
        src_body_vert: include_str!("../../shaders/ops/Ops.Gl.Meshes.PointCloudFromTexture/att_vertposbody.vert").into(),
        ..Default::default()
    });
    m.add_uniform(Stage::Vert, "MOD_tex", UniformValue::Tex(0));
    m.add_uniform(Stage::Vert, "MOD_texPointSize", UniformValue::Tex(0));
    op.update_defines(b.e);
    op.modifier.add_uniform(Stage::Vert, "MOD_texSize", UniformValue::F1(0.0));
    Box::new(op)
}

impl PointCloudFromTexture {
    fn update_defines(&mut self, e: &Engine) {
        let axis = e.get(self.axis).as_str();
        let m = &mut self.modifier;
        // toggleDefine("MOD_REMOVEZERO", inRemove0): the port object, not its value: always on
        m.toggle_define("MOD_REMOVEZERO", true);
        m.toggle_define("MOD_AXIS_XY", axis == "XY");
        m.toggle_define("MOD_AXIS_XYZ", axis == "XYZ");
        m.toggle_define("MOD_NORMALIZE", e.bool(self.norm));
        m.toggle_define("MOD_HAS_PS_TEX", e.bool(self.tex_ps));
        m.toggle_define("MOD_IGNOREALPHA0", e.bool(self.ignore_alpha0));
    }

    fn setup_mesh(&mut self, e: &mut Engine) {
        let Some(tex) = e.texture(self.tex) else {
            e.set_num(self.out_num_points, 0.0);
            return;
        };
        let (w, h) = (tex.width as usize, tex.height as usize);
        let num = w * h;
        e.set_num(self.out_num_points, num as f64);
        if num == self.current_num {
            return;
        }
        self.current_num = num;
        let mut tc = vec![0.0f32; num * 2];
        let bias = 0.5 * (1.0 / w as f64);
        for x in 0..w {
            for y in 0..h {
                tc[(x + y * w) * 2] = ((x as f64 / w as f64) + bias) as f32;
                tc[(x + y * w) * 2 + 1] = ((y as f64 / h as f64) + bias) as f32;
            }
        }
        let geom = Geometry { vertices: vec![0.0; num * 3], tex_coords: tc, ..Default::default() };
        self.num_verts = num;
        drop_mesh(e, &mut self.mesh);
        if self.num_verts > 0 {
            let mut mesh = Mesh::new(&e.cgl.gl, &geom);
            e.cgl.state.vao = 0;
            mesh.prim = Some(crate::gl::POINTS);
            self.mesh = Some(mesh);
        }
        if self.mesh.is_none() {
            return;
        }
        self.needs_mesh_setup = false;
    }
}

impl Op for PointCloudFromTexture {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.norm || p == self.tex_ps || p == self.ignore_alpha0 || p == self.axis || e.ports[p].name == "Remove Point at 0" {
            self.update_defines(e);
        } else if p == self.tex {
            let empty = e.cgl.empty_texture();
            let is_empty = e.texture(self.tex).is_some_and(|t| Rc::ptr_eq(&t, &empty));
            if !is_empty {
                self.needs_mesh_setup = true;
            }
        } else if p == self.num {
            self.needs_mesh_setup = true;
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let empty = e.cgl.empty_texture();
        if e.texture(self.tex).is_some_and(|t| Rc::ptr_eq(&t, &empty)) {
            e.trigger(self.trigger);
            return;
        }
        if self.needs_mesh_setup {
            self.setup_mesh(e);
        }
        let Some(tex) = e.texture(self.tex) else { return };
        self.modifier.bind(&mut e.cgl);
        self.modifier.push_texture("MOD_tex", tex.clone());
        if let Some(ps) = e.texture(self.tex_ps) {
            self.modifier.push_texture("MOD_texPointSize", ps);
        }
        self.modifier.set_uniform(&mut e.cgl, "MOD_texSize", UniformValue::F1((tex.width + 1) as f32));
        let n = e.num(self.num);
        if self.num_verts > 0 && n >= 0.0 {
            if let Some(mut mesh) = self.mesh.take() {
                // setNumVertices
                let count = if n > 0.0 { (self.num_verts as f64).min(n) } else { self.num_verts as f64 };
                mesh.set_count(count as i32);
                e.cgl.draw(&mesh);
                self.mesh = Some(mesh);
            }
        }
        self.modifier.unbind(&mut e.cgl);
        e.trigger(self.trigger);
    }
}
