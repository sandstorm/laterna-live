//! Point clouds, point materials, mesh instancing and geometry objects.
//! Geometry travels between ops as `Value::Obj(Rc<cgl::Geometry>)` (CGL.Geometry).

use crate::cgl::{attribute_slot, Geometry, Mesh, Shader, ShaderId, ShaderModule, Stage, UniformValue};
use crate::shadermod::{module_prefix, ModuleDef, ShaderModifier};
use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::gl;
use crate::glm::{self, Mat4, DEG2RAD};
use std::rc::Rc;

/// A CGL.Geometry carried by a port, if any.
fn geometry(e: &Engine, p: PortId) -> Option<Rc<Geometry>> {
    match e.get(p) {
        Value::Obj(o) => o.clone().downcast::<Geometry>().ok(),
        _ => None,
    }
}

fn array(e: &Engine, p: PortId) -> Option<Rc<Vec<f64>>> {
    match e.get(p) {
        Value::Arr(a) => Some(a.clone()),
        _ => None,
    }
}

/// arr[i] as JavaScript reads it: undefined (NaN in a Float32Array / arithmetic) past the end
fn at(a: &[f64], i: usize) -> f64 {
    a.get(i).copied().unwrap_or(f64::NAN)
}

fn new_mesh(e: &mut Engine, g: &Geometry) -> Mesh {
    let m = Mesh::new(&e.cgl.gl, g);
    e.cgl.state.vao = 0; // Mesh::new leaves no VAO bound
    m
}

fn drop_mesh(e: &mut Engine, mesh: &mut Option<Mesh>) {
    if let Some(mut m) = mesh.take() {
        m.dispose(&e.cgl.gl);
    }
}

// Ops.Gl.Meshes.PointCloudFromArray (v1, v2) -----------------------------------------------------

struct PointCloudFromArray {
    v2: bool,
    arr: PortId,
    num_points: PortId,
    trigger: PortId,
    geom_out: PortId,
    tc_random: PortId,
    seed: PortId,
    coords: PortId,
    point_sizes: PortId,
    vert_cols: PortId,
    mesh: Option<Mesh>,
    /// geom.vertices.length (the geometry is rebuilt from scratch every time)
    geom_len: usize,
    /// geom.getAttribute("attrPointSize") exists
    has_point_size_attr: bool,
    deactivated: bool,
    needs_rebuild: bool,
}

pub fn point_cloud_from_array(b: &mut Builder) -> Box<dyn Op> {
    point_cloud(b, false)
}
pub fn point_cloud_from_array_v2(b: &mut Builder) -> Box<dyn Op> {
    point_cloud(b, true)
}

fn point_cloud(b: &mut Builder, v2: bool) -> Box<dyn Op> {
    b.in_trigger("exe");
    Box::new(PointCloudFromArray {
        v2,
        arr: b.in_array("Array"),
        num_points: b.in_float("Num Points", 0.0),
        trigger: b.out_trigger("Trigger out"),
        geom_out: b.out_object("Geometry"),
        tc_random: b.in_bool("Scramble Texcoords", true),
        seed: b.in_float("Seed", 1.0),
        coords: b.in_array("Coordinates"),
        point_sizes: b.in_array("Point sizes"),
        vert_cols: b.in_array("Vertex Colors"),
        mesh: None,
        geom_len: 0,
        has_point_size_attr: false,
        deactivated: false,
        needs_rebuild: true,
    })
}

impl PointCloudFromArray {
    fn reset(&mut self, e: &Engine) {
        self.deactivated = matches!(e.get(self.arr), Value::None);
        self.needs_rebuild = !self.deactivated;
    }

    fn update_num_verts(&mut self, e: &Engine) {
        // v1 calls setNumVertices, which an indexed mesh (always the case here) ignores
        if !self.v2 {
            return;
        }
        if let Some(mesh) = &mut self.mesh {
            let n = e.num(self.num_points);
            let all = (self.geom_len / 3) as f64;
            let c = if n == 0.0 { all } else { all.min(n) };
            mesh.set_count(c as i32);
        }
    }

    fn rebuild(&mut self, e: &mut Engine) {
        let verts = match array(e, self.arr) {
            Some(a) => a,
            None if self.v2 => Rc::new(vec![]),
            None => return,
        };
        if !self.v2 && verts.is_empty() {
            return;
        }
        if verts.len() % 3 != 0 {
            return; // "Array length not multiple of 3"
        }
        let gl = e.cgl.gl;
        if self.geom_len == verts.len() && self.mesh.is_some() && !e.is_linked(self.coords) && !e.is_linked(self.vert_cols) && !self.has_point_size_attr {
            // only the positions changed
            let pos: Vec<f32> = verts.iter().map(|&v| v as f32).collect();
            self.mesh.as_mut().unwrap().set_vertex_attribute(&gl, 0, &pos, 3);
            e.cgl.state.vao = 0;
            self.needs_rebuild = false;
            return;
        }
        // geom.clear()
        self.geom_len = 0;
        self.has_point_size_attr = false;
        let num = verts.len() / 3;
        if num == 0 {
            return;
        }
        let mut tex_coords: Vec<f32> = vec![];
        if !e.is_linked(self.coords) {
            e.random_seed = e.num(self.seed);
            let rnd = e.bool(self.tc_random);
            for i in 0..num {
                if rnd {
                    tex_coords.push(e.seeded_random() as f32);
                    tex_coords.push(e.seeded_random() as f32);
                } else {
                    tex_coords.push((i as f64 / num as f64) as f32);
                    tex_coords.push((i as f64 / num as f64) as f32);
                }
            }
        }
        let mut colors: Vec<f32> = vec![];
        if let Some(c) = array(e, self.vert_cols) {
            if c.len() != num * 4 {
                drop_mesh(e, &mut self.mesh); // "Color array does not have the correct length"
                return;
            }
            colors = c.iter().map(|&v| v as f32).collect();
        }
        let mut sizes: Vec<f32> = vec![];
        if let Some(s) = array(e, self.point_sizes) {
            if s.len() != num {
                drop_mesh(e, &mut self.mesh);
                return;
            }
            sizes = s.iter().map(|&v| v as f32).collect();
        }
        self.has_point_size_attr = true; // set with [] when there are no sizes
        if e.is_linked(self.coords) {
            tex_coords = array(e, self.coords).map(|a| a.iter().map(|&v| v as f32).collect()).unwrap_or_default();
        }
        // geom.setPointVertices + setTexCoords
        let g = Geometry {
            vertices: verts.iter().map(|&v| v as f32).collect(),
            tex_coords,
            indices: (0..num as u32).collect(),
            ..Default::default()
        };
        self.geom_len = verts.len();
        drop_mesh(e, &mut self.mesh);
        let mut mesh = new_mesh(e, &g);
        mesh.prim = Some(gl::POINTS);
        mesh.set_vertex_attribute(&gl, attribute_slot("attrVertColor").unwrap(), &colors, 4);
        mesh.set_vertex_attribute(&gl, attribute_slot("attrPointSize").unwrap(), &sizes, 1);
        e.cgl.state.vao = 0;
        self.mesh = Some(mesh);
        e.set(self.geom_out, Value::Obj(Rc::new(g)));
        self.update_num_verts(e);
        self.needs_rebuild = false;
    }
}

impl Op for PointCloudFromArray {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.coords || p == self.tc_random {
            drop_mesh(e, &mut self.mesh);
            self.needs_rebuild = true;
        } else if p == self.vert_cols {
            self.needs_rebuild = true; // onChange (onLinkChanged resets too)
        } else if p == self.num_points {
            self.update_num_verts(e);
        } else if p == self.point_sizes {
            let Some(s) = array(e, self.point_sizes) else { return };
            if !self.has_point_size_attr {
                self.reset(e);
            }
            if let Some(mesh) = &mut self.mesh {
                let data: Vec<f32> = s.iter().map(|&v| v as f32).collect();
                mesh.set_vertex_attribute(&e.cgl.gl, attribute_slot("attrPointSize").unwrap(), &data, 1);
                e.cgl.state.vao = 0;
            }
        } else if p == self.seed || p == self.arr {
            self.reset(e);
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.needs_rebuild || self.mesh.is_none() {
            self.rebuild(e);
        }
        if !self.deactivated {
            if let Some(mesh) = &self.mesh {
                e.cgl.draw(mesh);
            }
        }
        e.trigger(self.trigger);
    }
}

// Point materials ---------------------------------------------------------------------------------

/// Binds `textures` to units 0.. in push order and points their sampler uniforms at them
/// (shader.pushTexture).
fn push_textures(e: &mut Engine, shader: ShaderId, textures: &[(&str, Option<Rc<crate::texture::Texture>>)]) {
    let mut unit = 0;
    for (name, tex) in textures {
        if let Some(t) = tex {
            e.cgl.shaders[shader].set_uniform(name, UniformValue::Tex(unit));
            e.cgl.set_texture(unit as u32, t.tex);
            unit += 1;
        }
    }
}

fn blend_func(e: &Engine, src: gl::GLenum, dst: gl::GLenum) {
    unsafe { (e.cgl.gl.BlendFuncSeparate)(src, dst, src, dst) };
}

// Ops.Gl.Shader.PointMaterial_v6 -----------------------------------------------------------------

struct PointMaterialV6 {
    point_size: PortId,
    pixel_size: PortId,
    random_size: PortId,
    round: PortId,
    round_aa: PortId,
    scale_dist: PortId,
    rgba: [PortId; 4],
    vert_cols: PortId,
    texture: PortId,
    tex_mul_color: PortId,
    tex_mask: PortId,
    mask_chan: PortId,
    tex_colorize: PortId,
    colorize_random: PortId,
    tex_opacity: PortId,
    tex_point_size: PortId,
    ps_chan: PortId,
    ps_mul: PortId,
    ps_map: PortId,
    flip: PortId,
    atlas_xfade: PortId,
    atlas_repeat: PortId,
    atlas_lookup: PortId,
    tex_rot: PortId,
    min_point_size: PortId,
    trigger: PortId,
    shader: ShaderId,
}

pub fn point_material_v6(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let point_size = b.in_float("PointSize", 3.0);
    let pixel_size = b.in_bool("Size in Pixels", false);
    let random_size = b.in_float("Random Size", 0.0);
    let round = b.in_bool("Round", true);
    let round_aa = b.in_bool("Round Antialias", false);
    let scale_dist = b.in_bool("Scale by Distance", false);
    let (r, g, bl) = (b.random(), b.random(), b.random());
    let rgba = [b.in_float("r", r), b.in_float("g", g), b.in_float("b", bl), b.in_float("a", 1.0)];
    let mut op = PointMaterialV6 {
        point_size,
        pixel_size,
        random_size,
        round,
        round_aa,
        scale_dist,
        rgba,
        vert_cols: b.in_bool("Vertex Colors", false),
        texture: b.in_texture("texture"),
        tex_mul_color: b.in_bool("Colorize Texture", false),
        tex_mask: b.in_texture("Texture Mask"),
        mask_chan: b.in_string("Mask Channel", "R"),
        tex_colorize: b.in_texture("Texture Colorize"),
        colorize_random: b.in_bool("Colorize Randomize", false),
        tex_opacity: b.in_texture("Texture Opacity"),
        tex_point_size: b.in_texture("Texture Point Size"),
        ps_chan: b.in_string("Point Size Channel", "R"),
        ps_mul: b.in_float("Texture Point Size Mul", 1.0),
        ps_map: b.in_string("Map Size 0", "Black"),
        flip: b.in_bool("Flip Texture", false),
        atlas_xfade: b.in_bool("Atlas Cross Fade", false),
        atlas_repeat: b.in_float("Atlas Repeat X ", 1.0),
        atlas_lookup: b.in_texture("Atlas Lookup"),
        tex_rot: b.in_texture("Rotate Texture"),
        min_point_size: b.in_float("Min Point Size", 0.0),
        trigger: b.out_trigger("trigger"),
        shader: 0,
    };
    b.out_object("shader");
    let mut s = Shader::new("PointMaterial", include_str!("../../shaders/ops/Ops.Gl.Shader.PointMaterial_v6/att_pointmat.vert"), include_str!("../../shaders/ops/Ops.Gl.Shader.PointMaterial_v6/att_pointmat.frag"));
    s.set_modules(&["MODULE_VERTEX_POSITION", "MODULE_COLOR", "MODULE_BEGIN_FRAG"]);
    s.define("MAKE_ROUND", "");
    for n in ["pointSize", "texPointSizeMul", "randomSize", "minPointSize"] {
        s.add_uniform(Stage::Undeclared, n, UniformValue::F1(0.0));
    }
    s.add_uniform(Stage::Undeclared, "color", UniformValue::F4([0.0; 4]));
    s.add_uniform(Stage::Undeclared, "atlasNumX", UniformValue::F1(1.0));
    s.add_uniform(Stage::Undeclared, "pixelRatio", UniformValue::F1(1.0));
    s.add_uniform(Stage::Undeclared, "canvasWidth", UniformValue::F1(0.0));
    s.add_uniform(Stage::Undeclared, "canvasHeight", UniformValue::F1(0.0));
    for n in ["diffTex", "texColorize", "texOpacity", "texPointSize", "texMask", "texAtlasLookup", "texRot"] {
        s.add_uniform(Stage::Undeclared, n, UniformValue::Tex(0));
    }
    // CGL.Shader defines HAS_TEXTURES when the shader has sampler uniforms
    s.define("HAS_TEXTURES", "");
    s.prim = Some(gl::POINTS);
    op.shader = b.e.cgl.add_shader(s);
    Box::new(op)
}

impl PointMaterialV6 {
    fn update_defines(&self, e: &mut Engine) {
        let use_atlas = e.num(self.atlas_repeat) > 1.0 || e.is_linked(self.atlas_lookup);
        let str_is = |e: &Engine, p: PortId, v: &str| e.get(p).as_str() == v;
        let defs = [
            ("USE_ATLAS", use_atlas),
            ("SCALE_BY_DISTANCE", e.bool(self.scale_dist)),
            ("MAKE_ROUND", e.bool(self.round)),
            ("MAKE_ROUNDAA", e.bool(self.round_aa)),
            ("ATLAS_XFADE", e.bool(self.atlas_xfade)),
            ("VERTEX_COLORS", e.bool(self.vert_cols)),
            ("RANDOM_COLORIZE", e.bool(self.colorize_random)),
            ("HAS_TEXTURE_DIFFUSE", e.texture(self.texture).is_some()),
            ("HAS_TEXTURE_MASK", e.is_linked(self.tex_mask)),
            ("HAS_TEXTURE_COLORIZE", e.is_linked(self.tex_colorize)),
            ("HAS_TEXTURE_OPACITY", e.is_linked(self.tex_opacity)),
            ("HAS_TEXTURE_POINTSIZE", e.is_linked(self.tex_point_size)),
            ("HAS_TEXTURE_ATLASLOOKUP", e.is_linked(self.atlas_lookup)),
            ("HAS_TEXTURE_ROT", e.is_linked(self.tex_rot)),
            ("TEXTURE_COLORIZE_MUL", e.bool(self.tex_mul_color)),
            ("FLIP_TEX", e.bool(self.flip)),
            ("TEXTURE_MASK_R", str_is(e, self.mask_chan, "R")),
            ("TEXTURE_MASK_A", str_is(e, self.mask_chan, "A")),
            ("TEXTURE_MASK_LUMI", str_is(e, self.mask_chan, "Luminance")),
            ("PIXELSIZE", e.bool(self.pixel_size)),
            ("POINTSIZE_CHAN_R", str_is(e, self.ps_chan, "R")),
            ("POINTSIZE_CHAN_G", str_is(e, self.ps_chan, "G")),
            ("POINTSIZE_CHAN_B", str_is(e, self.ps_chan, "B")),
            ("DOTSIZEREMAPABS", str_is(e, self.ps_map, "Grey")),
        ];
        let s = &mut e.cgl.shaders[self.shader];
        for (n, on) in defs {
            s.toggle_define(n, on);
        }
    }
}

impl Op for PointMaterialV6 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        let triggers = [
            self.scale_dist, self.atlas_repeat, self.round, self.round_aa, self.texture, self.tex_colorize, self.tex_mask, self.colorize_random,
            self.flip, self.mask_chan, self.pixel_size, self.tex_opacity, self.tex_point_size, self.ps_map, self.ps_chan, self.tex_mul_color,
            self.atlas_lookup, self.tex_rot, self.vert_cols,
        ];
        if triggers.contains(&p) {
            self.update_defines(e);
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let (w, h) = (e.cgl.width, e.cgl.height);
        let f = |p: PortId| UniformValue::F1(e.num(p) as f32);
        let vals = [
            ("pointSize", f(self.point_size)),
            ("texPointSizeMul", f(self.ps_mul)),
            ("randomSize", f(self.random_size)),
            ("minPointSize", f(self.min_point_size)),
            ("color", UniformValue::F4(self.rgba.map(|p| e.num(p) as f32))),
            ("atlasNumX", f(self.atlas_repeat)),
            ("pixelRatio", UniformValue::F1(1.0)),
            ("canvasWidth", UniformValue::F1(w)),
            ("canvasHeight", UniformValue::F1(h)),
        ];
        let s = &mut e.cgl.shaders[self.shader];
        for (n, v) in vals {
            s.set_uniform(n, v);
        }
        let textures = [
            ("diffTex", e.texture(self.texture)),
            ("texMask", e.texture(self.tex_mask)),
            ("texColorize", e.texture(self.tex_colorize)),
            ("texOpacity", e.texture(self.tex_opacity)),
            ("texPointSize", e.texture(self.tex_point_size)),
            ("texAtlasLookup", e.texture(self.atlas_lookup)),
            ("texRot", e.texture(self.tex_rot)),
        ];
        push_textures(e, self.shader, &textures);
        e.cgl.push_shader(self.shader);
        e.trigger(self.trigger);
        e.cgl.pop_shader();
    }
}


// Ops.Gl.Shader.PointMaterial_v3 / _v4 -----------------------------------------------------------------
// Defines are only set when a port changes (not at construction); the texture defines follow the texture
// value. v4 adds "Random Atlas" / "Atlas Repeat X" (define ATLAS_NUMX, uniform atlasNumX).

struct PointMaterialV4 {
    point_size: PortId,
    pixel_size: PortId,
    random_size: PortId,
    round: PortId,
    round_aa: PortId,
    scale_dist: PortId,
    rgba: [PortId; 4],
    vert_cols: PortId,
    texture: PortId,
    tex_mul_color: PortId,
    tex_mask: PortId,
    mask_chan: PortId,
    tex_colorize: PortId,
    colorize_random: PortId,
    tex_opacity: PortId,
    tex_point_size: PortId,
    ps_chan: PortId,
    ps_mul: PortId,
    ps_map: PortId,
    flip: PortId,
    /// v4: Random Atlas, Atlas Repeat X
    atlas: Option<(PortId, PortId)>,
    trigger: PortId,
    shader: ShaderId,
    /// name of the opacity sampler uniform (v3: "TextureOpacity", which the shader does not use)
    opacity_uniform: &'static str,
}

pub fn point_material_v3(b: &mut Builder) -> Box<dyn Op> {
    point_material_v34(b, true)
}

pub fn point_material_v4(b: &mut Builder) -> Box<dyn Op> {
    point_material_v34(b, false)
}

fn point_material_v34(b: &mut Builder, v3: bool) -> Box<dyn Op> {
    b.in_trigger("render");
    let point_size = b.in_float("PointSize", 3.0);
    let pixel_size = b.in_bool("Size in Pixels", false);
    let random_size = b.in_float("Random Size", 0.0);
    let round = b.in_bool("Round", true);
    let round_aa = b.in_bool("Round Antialias", false);
    let scale_dist = b.in_bool("Scale by Distance", false);
    let (r, g, bl) = (b.random(), b.random(), b.random());
    let rgba = [b.in_float("r", r), b.in_float("g", g), b.in_float("b", bl), b.in_float("a", 1.0)];
    let mut op = PointMaterialV4 {
        point_size,
        pixel_size,
        random_size,
        round,
        round_aa,
        scale_dist,
        rgba,
        vert_cols: b.in_bool("Vertex Colors", false),
        texture: b.in_texture("texture"),
        tex_mul_color: b.in_bool("Colorize Texture", false),
        tex_mask: b.in_texture("Texture Mask"),
        mask_chan: b.in_string("Mask Channel", "R"),
        tex_colorize: b.in_texture("Texture Colorize"),
        colorize_random: b.in_bool("Colorize Randomize", true),
        tex_opacity: b.in_texture("Texture Opacity"),
        tex_point_size: b.in_texture("Texture Point Size"),
        ps_chan: b.in_string("Point Size Channel", "R"),
        ps_mul: b.in_float("Texture Point Size Mul", 1.0),
        ps_map: b.in_string("Map Size 0", "Black"),
        flip: b.in_bool("Flip Texture", false),
        atlas: (!v3).then(|| (b.in_bool("Random Atlas", false), b.in_float("Atlas Repeat X", 4.0))),
        trigger: b.out_trigger("trigger"),
        shader: 0,
        opacity_uniform: if v3 { "TextureOpacity" } else { "texOpacity" },
    };
    b.out_object("shader");
    let mut s = if v3 {
        Shader::new("PointMaterial", include_str!("../../shaders/ops/Ops.Gl.Shader.PointMaterial_v3/att_pointmat.vert"), include_str!("../../shaders/ops/Ops.Gl.Shader.PointMaterial_v3/att_pointmat.frag"))
    } else {
        Shader::new("PointMaterial", include_str!("../../shaders/ops/Ops.Gl.Shader.PointMaterial_v4/att_pointmat.vert"), include_str!("../../shaders/ops/Ops.Gl.Shader.PointMaterial_v4/att_pointmat.frag"))
    };
    s.set_modules(&["MODULE_VERTEX_POSITION", "MODULE_COLOR", "MODULE_BEGIN_FRAG"]);
    s.define("MAKE_ROUND", "");
    for n in ["pointSize", "texPointSizeMul", "randomSize"] {
        s.add_uniform(Stage::Undeclared, n, UniformValue::F1(0.0));
    }
    s.add_uniform(Stage::Undeclared, "color", UniformValue::F4([0.0; 4]));
    if !v3 {
        s.add_uniform(Stage::Undeclared, "atlasNumX", UniformValue::F1(4.0));
    }
    s.add_uniform(Stage::Undeclared, "canvasWidth", UniformValue::F1(0.0));
    s.add_uniform(Stage::Undeclared, "canvasHeight", UniformValue::F1(0.0));
    for n in ["diffTex", "texColorize", op.opacity_uniform, "texPointSize", "texMask"] {
        s.add_uniform(Stage::Undeclared, n, UniformValue::Tex(0));
    }
    s.define("HAS_TEXTURES", "");
    s.prim = Some(gl::POINTS);
    op.shader = b.e.cgl.add_shader(s);
    Box::new(op)
}

impl PointMaterialV4 {
    fn update_defines(&self, e: &mut Engine) {
        let str_is = |e: &Engine, p: PortId, v: &str| e.get(p).as_str() == v;
        let has = |e: &Engine, p: PortId| e.texture(p).is_some();
        let mut defs = vec![
            ("SCALE_BY_DISTANCE", e.bool(self.scale_dist)),
            ("MAKE_ROUND", e.bool(self.round)),
            ("MAKE_ROUNDAA", e.bool(self.round_aa)),
            ("VERTEX_COLORS", e.bool(self.vert_cols)),
            ("RANDOM_COLORIZE", e.bool(self.colorize_random)),
            ("HAS_TEXTURE_DIFFUSE", has(e, self.texture)),
            ("HAS_TEXTURE_MASK", has(e, self.tex_mask)),
            ("HAS_TEXTURE_COLORIZE", has(e, self.tex_colorize)),
            ("HAS_TEXTURE_OPACITY", has(e, self.tex_opacity)),
            ("HAS_TEXTURE_POINTSIZE", has(e, self.tex_point_size)),
            ("TEXTURE_COLORIZE_MUL", e.bool(self.tex_mul_color)),
            ("FLIP_TEX", e.bool(self.flip)),
            ("TEXTURE_MASK_R", str_is(e, self.mask_chan, "R")),
            ("TEXTURE_MASK_A", str_is(e, self.mask_chan, "A")),
            ("TEXTURE_MASK_LUMI", str_is(e, self.mask_chan, "Luminance")),
            ("PIXELSIZE", e.bool(self.pixel_size)),
            ("POINTSIZE_CHAN_R", str_is(e, self.ps_chan, "R")),
            ("POINTSIZE_CHAN_G", str_is(e, self.ps_chan, "G")),
            ("POINTSIZE_CHAN_B", str_is(e, self.ps_chan, "B")),
            ("DOTSIZEREMAPABS", str_is(e, self.ps_map, "Grey")),
        ];
        if let Some((rand_atlas, _)) = self.atlas {
            defs.insert(0, ("ATLAS_NUMX", e.bool(rand_atlas)));
        }
        let s = &mut e.cgl.shaders[self.shader];
        for (n, on) in defs {
            s.toggle_define(n, on);
        }
    }
}

impl Op for PointMaterialV4 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        let mut triggers = vec![
            self.scale_dist, self.round, self.round_aa, self.texture, self.tex_colorize, self.tex_mask, self.colorize_random, self.flip,
            self.mask_chan, self.pixel_size, self.tex_opacity, self.tex_point_size, self.ps_map, self.ps_chan, self.tex_mul_color, self.vert_cols,
        ];
        if let Some((rand_atlas, _)) = self.atlas {
            triggers.push(rand_atlas);
        }
        if triggers.contains(&p) {
            self.update_defines(e);
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let (w, h) = (e.cgl.width, e.cgl.height);
        let f = |p: PortId| UniformValue::F1(e.num(p) as f32);
        let mut vals = vec![
            ("pointSize", f(self.point_size)),
            ("texPointSizeMul", f(self.ps_mul)),
            ("randomSize", f(self.random_size)),
            ("color", UniformValue::F4(self.rgba.map(|p| e.num(p) as f32))),
            ("canvasWidth", UniformValue::F1(w)),
            ("canvasHeight", UniformValue::F1(h)),
        ];
        if let Some((_, num_x)) = self.atlas {
            vals.push(("atlasNumX", f(num_x)));
        }
        let s = &mut e.cgl.shaders[self.shader];
        for (n, v) in vals {
            s.set_uniform(n, v);
        }
        let textures = [
            ("diffTex", e.texture(self.texture)),
            ("texMask", e.texture(self.tex_mask)),
            ("texColorize", e.texture(self.tex_colorize)),
            (self.opacity_uniform, e.texture(self.tex_opacity)),
            ("texPointSize", e.texture(self.tex_point_size)),
        ];
        push_textures(e, self.shader, &textures);
        e.cgl.push_shader(self.shader);
        e.trigger(self.trigger);
        e.cgl.pop_shader();
    }
}
// Ops.Gl.Shader.PointMaterial_v2 -----------------------------------------------------------------

struct PointMaterialV2 {
    point_size: PortId,
    random_size: PortId,
    round: PortId,
    scale_dist: PortId,
    rgba: [PortId; 4],
    premultiplied: PortId,
    vert_cols: PortId,
    texture: PortId,
    tex_mask: PortId,
    mask_chan: PortId,
    tex_colorize: PortId,
    colorize_random: PortId,
    flip: PortId,
    trigger: PortId,
    shader: ShaderId,
}

pub fn point_material_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let point_size = b.in_float("PointSize", 3.0);
    let random_size = b.in_float("Random Size", 3.0);
    let round = b.in_bool("Round", true);
    let scale_dist = b.in_bool("Scale by Distance", false);
    let (r, g, bl) = (b.random(), b.random(), b.random());
    let rgba = [b.in_float("r", r), b.in_float("g", g), b.in_float("b", bl), b.in_float("a", 1.0)];
    let mut op = PointMaterialV2 {
        point_size,
        random_size,
        round,
        scale_dist,
        rgba,
        premultiplied: b.in_bool("preMultiplied alpha", false),
        vert_cols: b.in_bool("Vertex Colors", false),
        texture: b.in_texture("texture"),
        tex_mask: b.in_texture("Texture Mask"),
        mask_chan: b.in_string("Mask Channel", "R"),
        tex_colorize: b.in_texture("Texture Colorize"),
        colorize_random: b.in_bool("Colorize Randomize", true),
        flip: b.in_bool("Flip Texture", false),
        trigger: b.out_trigger("trigger"),
        shader: 0,
    };
    b.out_object("shader");
    let mut s = Shader::new("PointMaterial", include_str!("../../shaders/ops/Ops.Gl.Shader.PointMaterial_v2/att_shader.vert"), include_str!("../../shaders/ops/Ops.Gl.Shader.PointMaterial_v2/att_shader.frag"));
    s.set_modules(&["MODULE_VERTEX_POSITION", "MODULE_COLOR", "MODULE_BEGIN_FRAG"]);
    s.define("MAKE_ROUND", "");
    s.add_uniform(Stage::Undeclared, "pointSize", UniformValue::F1(0.0));
    s.add_uniform(Stage::Undeclared, "randomSize", UniformValue::F1(0.0));
    s.add_uniform(Stage::Undeclared, "color", UniformValue::F4([0.0; 4]));
    s.add_uniform(Stage::Undeclared, "canvasWidth", UniformValue::F1(0.0));
    s.add_uniform(Stage::Undeclared, "canvasHeight", UniformValue::F1(0.0));
    for n in ["diffTex", "texColorize", "texMask"] {
        s.add_uniform(Stage::Undeclared, n, UniformValue::Tex(0));
    }
    s.define("HAS_TEXTURES", "");
    s.prim = Some(gl::POINTS);
    op.shader = b.e.cgl.add_shader(s);
    Box::new(op)
}

impl Op for PointMaterialV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        let triggers = [self.scale_dist, self.round, self.texture, self.tex_colorize, self.tex_mask, self.colorize_random, self.flip, self.mask_chan, self.vert_cols];
        if !triggers.contains(&p) {
            return;
        }
        let chan = e.get(self.mask_chan).as_str();
        let defs = [
            ("SCALE_BY_DISTANCE", e.bool(self.scale_dist)),
            ("MAKE_ROUND", e.bool(self.round)),
            ("VERTEX_COLORS", e.bool(self.vert_cols)),
            ("RANDOM_COLORIZE", e.bool(self.colorize_random)),
            ("HAS_TEXTURE_DIFFUSE", e.texture(self.texture).is_some()),
            ("HAS_TEXTURE_MASK", e.texture(self.tex_mask).is_some()),
            ("HAS_TEXTURE_COLORIZE", e.texture(self.tex_colorize).is_some()),
            ("FLIP_TEX", e.bool(self.flip)),
            ("TEXTURE_MASK_R", chan == "R"),
            ("TEXTURE_MASK_A", chan == "A"),
            ("TEXTURE_MASK_LUMI", chan == "Luminance"),
        ];
        let s = &mut e.cgl.shaders[self.shader];
        for (n, on) in defs {
            s.toggle_define(n, on);
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let vals = [
            ("pointSize", UniformValue::F1(e.num(self.point_size) as f32)),
            ("randomSize", UniformValue::F1(e.num(self.random_size) as f32)),
            ("color", UniformValue::F4(self.rgba.map(|p| e.num(p) as f32))),
            ("canvasWidth", UniformValue::F1(e.cgl.width)),
            ("canvasHeight", UniformValue::F1(e.cgl.height)),
        ];
        let s = &mut e.cgl.shaders[self.shader];
        for (n, v) in vals {
            s.set_uniform(n, v);
        }
        let textures = [("diffTex", e.texture(self.texture)), ("texMask", e.texture(self.tex_mask)), ("texColorize", e.texture(self.tex_colorize))];
        push_textures(e, self.shader, &textures);
        e.cgl.push_shader(self.shader);
        let pm = e.bool(self.premultiplied);
        if pm {
            blend_func(e, gl::ONE, gl::ONE_MINUS_SRC_ALPHA);
        }
        e.trigger(self.trigger);
        if pm {
            blend_func(e, gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
        }
        e.cgl.pop_shader();
    }
}

// Ops.Gl.Shader.PointMaterial (v1) ---------------------------------------------------------------

struct PointMaterialV1 {
    point_size: PortId,
    random_size: PortId,
    round: PortId,
    scale_dist: PortId,
    rgba: [PortId; 4],
    premultiplied: PortId,
    vert_cols: PortId,
    texture: PortId,
    tex_mask: PortId,
    colorize: PortId,
    lookup: PortId,
    trigger: PortId,
    shader: ShaderId,
}

pub fn point_material_v1(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let point_size = b.in_float("PointSize", 3.0);
    let random_size = b.in_float("Random Size", 3.0);
    let round = b.in_bool("Round", true);
    let scale_dist = b.in_bool("Scale by Distance", false);
    let (r, g, bl) = (b.random(), b.random(), b.random());
    let rgba = [b.in_float("r", r), b.in_float("g", g), b.in_float("b", bl), b.in_float("a", 1.0)];
    let mut op = PointMaterialV1 {
        point_size,
        random_size,
        round,
        scale_dist,
        rgba,
        premultiplied: b.in_bool("preMultiplied alpha", false),
        vert_cols: b.in_bool("Vertex Colors", false),
        texture: b.in_texture("texture"),
        tex_mask: b.in_texture("Texture Mask"),
        colorize: b.in_bool("colorizeTexture", false),
        lookup: b.in_bool("texture Lookup", false),
        trigger: b.out_trigger("trigger"),
        shader: 0,
    };
    b.out_object("shader");
    let mut s = Shader::new("PointMaterial", include_str!("../../shaders/ops/Ops.Gl.Shader.PointMaterial/att_shader.vert"), include_str!("../../shaders/ops/Ops.Gl.Shader.PointMaterial/att_shader.frag"));
    s.set_modules(&["MODULE_VERTEX_POSITION", "MODULE_COLOR", "MODULE_BEGIN_FRAG"]);
    s.define("MAKE_ROUND", "");
    for n in ["pointSize", "randomSize", "r", "g", "b", "a", "canvasWidth", "canvasHeight"] {
        s.add_uniform(Stage::Undeclared, n, UniformValue::F1(0.0));
    }
    s.prim = Some(gl::POINTS);
    op.shader = b.e.cgl.add_shader(s);
    Box::new(op)
}

impl Op for PointMaterialV1 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        let on = e.ports[p].value.truthy();
        let s = &mut e.cgl.shaders[self.shader];
        if p == self.scale_dist {
            s.toggle_define("SCALE_BY_DISTANCE", on);
        } else if p == self.round {
            s.toggle_define("MAKE_ROUND", on);
        } else if p == self.colorize {
            s.toggle_define("COLORIZE_TEXTURE", on);
        } else if p == self.lookup {
            s.toggle_define("LOOKUP_TEXTURE", on);
        } else if p == self.vert_cols {
            s.toggle_define("VERTEX_COLORS", on);
        } else if p == self.texture || p == self.tex_mask {
            // the sampler uniform exists only while a texture is set (HAS_TEXTURES follows it)
            let (uni, def, unit) = if p == self.texture { ("diffTex", "HAS_TEXTURE_DIFFUSE", 0) } else { ("texMask", "HAS_TEXTURE_MASK", 1) };
            let has = s.uniforms.iter().any(|u| u.name == uni);
            if on && !has {
                s.toggle_define(def, true);
                s.add_uniform(Stage::Undeclared, uni, UniformValue::Tex(unit));
            } else if !on {
                s.remove_uniform(uni);
                s.toggle_define(def, false);
            }
            let any = s.uniforms.iter().any(|u| matches!(u.value, UniformValue::Tex(_)));
            s.toggle_define("HAS_TEXTURES", any);
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let mut vals = vec![
            ("pointSize", e.num(self.point_size)),
            ("randomSize", e.num(self.random_size)),
            ("canvasWidth", e.cgl.width as f64),
            ("canvasHeight", e.cgl.height as f64),
        ];
        for (n, p) in ["r", "g", "b", "a"].into_iter().zip(self.rgba) {
            vals.push((n, e.num(p)));
        }
        let s = &mut e.cgl.shaders[self.shader];
        for (n, v) in vals {
            s.set_uniform(n, UniformValue::F1(v as f32));
        }
        e.cgl.push_shader(self.shader);
        // bindTextures: fixed units
        if let Some(t) = e.texture(self.texture) {
            e.cgl.set_texture(0, t.tex);
        }
        if let Some(t) = e.texture(self.tex_mask) {
            e.cgl.set_texture(1, t.tex);
        }
        let pm = e.bool(self.premultiplied);
        if pm {
            blend_func(e, gl::ONE, gl::ONE_MINUS_SRC_ALPHA);
        }
        e.trigger(self.trigger);
        if pm {
            blend_func(e, gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
        }
        e.cgl.pop_shader();
    }
}

// Instancing --------------------------------------------------------------------------------------

/// mesh.setNumInstances(n): instanceIndex attribute 0..n when the count changes
fn set_num_instances(e: &mut Engine, mesh: &mut Mesh, n: f64) {
    let n = if n.is_nan() { 0 } else { n.max(0.0) as i32 };
    if mesh.instances != n {
        mesh.instances = n;
        let idx: Vec<f32> = (0..n).map(|i| i as f32).collect();
        mesh.set_instanced(&e.cgl.gl, attribute_slot("instanceIndex").unwrap(), &idx, 1);
        e.cgl.state.vao = 0;
    }
}

/// quat.normalize + mat4.fromQuat
fn from_quat(q: [f64; 4]) -> Mat4 {
    let len = q.iter().map(|v| v * v).sum::<f64>();
    let l = if len > 0.0 { 1.0 / len.sqrt() } else { 0.0 };
    let [x, y, z, w] = q.map(|v| v * l);
    let (x2, y2, z2) = (x + x, y + y, z + z);
    let (xx, yx, yy) = (x * x2, y * x2, y * y2);
    let (zx, zy, zz) = (z * x2, z * y2, z * z2);
    let (wx, wy, wz) = (w * x2, w * y2, w * z2);
    [
        1.0 - yy - zz, yx + wz, zx - wy, 0.0,
        yx - wz, 1.0 - xx - zz, zy + wx, 0.0,
        zx + wy, zy - wx, 1.0 - xx - yy, 0.0,
        0.0, 0.0, 0.0, 1.0,
    ]
    .map(|v| v as f32)
}

/// Rotation for the "Normals" rotation type: the rotation taking +x to the normal
fn normal_rotation(n: [f64; 3]) -> Mat4 {
    let up = [1.0, 0.0, 0.0];
    // vec3.cross + vec3.normalize into a Float32Array
    let c = [up[1] * n[2] - up[2] * n[1], up[2] * n[0] - up[0] * n[2], up[0] * n[1] - up[1] * n[0]].map(|v| v as f32 as f64);
    let len = c.iter().map(|v| v * v).sum::<f64>();
    let v = if len > 0.0 { c.map(|x| (x / len.sqrt()) as f32 as f64) } else { c };
    let angle = (up[0] * n[0] + up[1] * n[1] + up[2] * n[2]).acos();
    let s = (angle / 2.0).sin();
    let q = [s * v[0], s * v[1], s * v[2], (angle / 2.0).cos()].map(|x| x as f32 as f64);
    from_quat(q)
}

// Ops.Gl.MeshInstancer_v4 ------------------------------------------------------------------------

struct MeshInstancerV4 {
    geom: PortId,
    scale: PortId,
    do_limit: PortId,
    limit: PortId,
    translates: PortId,
    scales: PortId,
    rot: PortId,
    rot_meth: PortId,
    billboarding: PortId,
    blend_mode: PortId,
    colors: PortId,
    tex_coords: PortId,
    trigger: PortId,
    out_num: PortId,
    modifier: ShaderModifier,
    mesh: Option<Mesh>,
    num: usize,
    inst_colors: Vec<f32>,
    inst_tex_coords: Vec<f32>,
    array_changed_color: bool,
    array_changed_tex_coords: bool,
    recalc: bool,
    needs_update_defines: bool,
}

pub fn mesh_instancer_v4(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exe");
    let mut op = MeshInstancerV4 {
        geom: b.in_object("geom"),
        scale: b.in_float("Scale", 1.0),
        do_limit: b.in_bool("Limit Instances", false),
        limit: b.in_float("Limit", 100.0),
        translates: b.in_array("positions"),
        scales: b.in_array("Scale Array"),
        rot: b.in_array("Rotations"),
        rot_meth: b.in_string("Rotation Type", "Euler"),
        billboarding: b.in_string("Billboarding", "Off"),
        blend_mode: b.in_string("Material blend mode", "Multiply"),
        colors: b.in_array("Colors"),
        tex_coords: b.in_array("TexCoords"),
        trigger: b.out_trigger("Trigger Out"),
        out_num: b.out_number("Num"),
        modifier: ShaderModifier::new(),
        mesh: None,
        num: 0,
        inst_colors: vec![],
        inst_tex_coords: vec![],
        array_changed_color: true,
        array_changed_tex_coords: true,
        recalc: true,
        needs_update_defines: true,
    };
    let m = &mut op.modifier;
    m.toggle_define("INSTANCING", true);
    m.add_module(ModuleDef {
        title: "Ops.Gl.MeshInstancer_v4".into(),
        name: "MODULE_VERTEX_POSITION",
        priority: -2,
        src_head_vert: include_str!("../../shaders/ops/Ops.Gl.MeshInstancer_v4/att_instancer_head.vert").into(),
        src_body_vert: include_str!("../../shaders/ops/Ops.Gl.MeshInstancer_v4/att_instancer_body.vert").into(),
        ..Default::default()
    });
    m.add_module(ModuleDef {
        title: "Ops.Gl.MeshInstancer_v4".into(),
        name: "MODULE_VERTEX_MODELVIEW",
        src_body_vert: include_str!("../../shaders/ops/Ops.Gl.MeshInstancer_v4/att_billboard.vert").into(),
        ..Default::default()
    });
    m.add_module(ModuleDef {
        title: "Ops.Gl.MeshInstancer_v4".into(),
        name: "MODULE_COLOR",
        priority: -2,
        src_head_frag: include_str!("../../shaders/ops/Ops.Gl.MeshInstancer_v4/att_instancer_head.frag").into(),
        src_body_frag: include_str!("../../shaders/ops/Ops.Gl.MeshInstancer_v4/att_instancer_body.frag").into(),
        ..Default::default()
    });
    m.add_uniform(Stage::Vert, "MOD_scale", UniformValue::F1(1.0));
    Box::new(op)
}

impl MeshInstancerV4 {
    fn update_defines(&mut self, e: &Engine) {
        let bb = e.get(self.billboarding).as_str();
        let blend = e.get(self.blend_mode).as_str();
        let m = &mut self.modifier;
        m.toggle_define("BILLBOARDING", bb != "Off");
        m.toggle_define("BILLBOARDING_CYLINDRIC", bb == "Cylindrical");
        m.toggle_define("COLORIZE_INSTANCES", e.bool(self.colors));
        m.toggle_define("TEXCOORDS_INSTANCES", e.bool(self.tex_coords));
        m.toggle_define("BLEND_MODE_MULTIPLY", blend == "Multiply");
        m.toggle_define("BLEND_MODE_ADD", blend == "Add");
        m.toggle_define("BLEND_MODE_NONE", blend == "Normal");
        self.needs_update_defines = false;
    }

    fn setup_array(&mut self, e: &mut Engine) {
        if self.mesh.is_none() {
            return;
        }
        let transforms = array(e, self.translates).unwrap_or_else(|| Rc::new(vec![0.0; 3]));
        let num = transforms.len() / 3;
        self.num = num;
        if self.needs_update_defines {
            self.update_defines(e);
        }
        let col_arr = array(e, self.colors);
        let tc_arr = array(e, self.tex_coords);
        let scales = array(e, self.scales);
        let rot_arr = array(e, self.rot);
        let meth = e.get(self.rot_meth).as_str();

        if self.inst_colors.len() != num * 4 {
            self.array_changed_color = true;
            self.inst_colors = vec![0.0; num * 4];
        }
        if self.inst_tex_coords.len() != num * 4 {
            self.array_changed_tex_coords = true;
            self.inst_tex_coords = vec![0.0; num * 4];
        }
        let mut matrices = Vec::with_capacity(num * 16);
        for i in 0..num {
            let mut m = glm::translate(&glm::identity(), [at(&transforms, i * 3), at(&transforms, i * 3 + 1), at(&transforms, i * 3 + 2)].map(|v| v as f32));
            if let Some(r) = &rot_arr {
                match meth.as_str() {
                    "Quaternions" => m = glm::multiply(&m, &from_quat([at(r, i * 4), at(r, i * 4 + 1), at(r, i * 4 + 2), at(r, i * 4 + 3)])),
                    "Normals" => m = glm::multiply(&m, &normal_rotation([at(r, i * 3), at(r, i * 3 + 1), at(r, i * 3 + 2)])),
                    _ => {}
                }
                if meth == "Euler" {
                    m = glm::rotate_x(&m, at(r, i * 3) * DEG2RAD);
                    m = glm::rotate_y(&m, at(r, i * 3 + 1) * DEG2RAD);
                    m = glm::rotate_z(&m, at(r, i * 3 + 2) * DEG2RAD);
                }
            }
            if self.array_changed_color {
                if let Some(c) = &col_arr {
                    for k in 0..4 {
                        self.inst_colors[i * 4 + k] = at(c, i * 4 + k) as f32;
                    }
                }
            }
            if self.array_changed_tex_coords {
                if let Some(t) = &tc_arr {
                    for k in 0..4 {
                        self.inst_tex_coords[i * 4 + k] = at(t, i * 4 + k) as f32;
                    }
                }
            }
            // `scales.length > i` (sic): compares the length with the instance index
            m = match &scales {
                Some(s) if s.len() > i => glm::scale(&m, [at(s, i * 3), at(s, i * 3 + 1), at(s, i * 3 + 2)].map(|v| v as f32)),
                _ => glm::scale(&m, [1.0, 1.0, 1.0]),
            };
            matrices.extend_from_slice(&m);
        }
        let mut mesh = self.mesh.take().unwrap();
        set_num_instances(e, &mut mesh, num as f64);
        let gl = e.cgl.gl;
        mesh.set_instanced(&gl, attribute_slot("instMat").unwrap(), &matrices, 16);
        mesh.set_instanced(&gl, attribute_slot("instColor").unwrap(), &self.inst_colors, 4);
        mesh.set_instanced(&gl, attribute_slot("instTexCoords").unwrap(), &self.inst_tex_coords, 4);
        e.cgl.state.vao = 0;
        self.mesh = Some(mesh);
        self.modifier.toggle_define("HAS_TEXCOORDS", tc_arr.is_some());
        self.modifier.toggle_define("HAS_COLORS", col_arr.is_some());
        self.array_changed_color = false;
        self.recalc = false;
    }
}

impl Op for MeshInstancerV4 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.blend_mode {
            self.needs_update_defines = true;
        } else if [self.rot, self.scales, self.translates, self.rot_meth].contains(&p) {
            self.recalc = true;
        } else if p == self.billboarding || p == self.tex_coords {
            self.array_changed_tex_coords = true;
            self.recalc = true;
            self.needs_update_defines = true;
        } else if p == self.colors {
            self.array_changed_color = true;
            self.recalc = true;
            self.needs_update_defines = true;
        } else if p == self.geom {
            drop_mesh(e, &mut self.mesh);
            if let Some(g) = geometry(e, self.geom) {
                self.mesh = Some(new_mesh(e, &g));
                self.array_changed_color = true;
                self.recalc = true;
            }
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.mesh.is_none() {
            return;
        }
        if self.recalc {
            self.setup_array(e);
        }
        let scale = UniformValue::F1(e.num(self.scale) as f32);
        self.modifier.set_uniform(&mut e.cgl, "MOD_scale", scale);
        self.modifier.bind(&mut e.cgl);
        let n = if e.bool(self.do_limit) { (self.num as f64).min(e.num(self.limit)) } else { self.num as f64 };
        let mut mesh = self.mesh.take().unwrap();
        set_num_instances(e, &mut mesh, n);
        e.set_num(self.out_num, mesh.instances as f64);
        if mesh.instances > 0 {
            e.cgl.draw(&mesh);
        }
        self.mesh = Some(mesh);
        e.trigger(self.trigger);
        self.modifier.unbind(&mut e.cgl);
    }
}

// Ops.Gl.MeshInstancer_v2 ------------------------------------------------------------------------

const INSTANCER_V2_HEAD: &str = "\nUNI float do_instancing;\nUNI float MOD_scale;\n#ifdef INSTANCING\n   IN mat4 instMat;\n   OUT mat4 instModelMat;\n#endif\n";
const INSTANCER_V2_BODY: &str = "\n#ifdef INSTANCING\n    mMatrix*=instMat;\n    pos.xyz*=MOD_scale;\n#endif\n\n";

struct MeshInstancerV2 {
    geom: PortId,
    scale: PortId,
    do_limit: PortId,
    limit: PortId,
    translates: PortId,
    scales: PortId,
    rot: PortId,
    out_num: PortId,
    mesh: Option<Mesh>,
    /// the shader the module was added to, and the module's prefix
    shader: Option<ShaderId>,
    module: Option<String>,
    num: usize,
    has_matrices: bool,
    recalc: bool,
}

pub fn mesh_instancer_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exe");
    let (geom, scale) = (b.in_object("geom"), b.in_float("Scale", 1.0));
    let (do_limit, limit) = (b.in_bool("Limit Instances", false), b.in_float("Limit", 100.0));
    b.hide(limit); // updateLimit(): hidePort while "Limit Instances" is off
    Box::new(MeshInstancerV2 {
        geom,
        scale,
        do_limit,
        limit,
        translates: b.in_array("positions"),
        scales: b.in_array("Scale Array"),
        rot: b.in_array("Rotations"),
        out_num: b.out_number("Num"),
        mesh: None,
        shader: None,
        module: None,
        num: 0,
        has_matrices: false,
        recalc: true,
    })
}

impl MeshInstancerV2 {
    fn remove_module(&mut self, e: &mut Engine) {
        if let (Some(s), Some(prefix)) = (self.shader, &self.module) {
            let s = &mut e.cgl.shaders[s];
            s.toggle_define("INSTANCING", false);
            s.remove_modules(prefix);
            self.shader = None;
        }
    }

    fn setup_array(&mut self, e: &mut Engine) {
        let Some(mut mesh) = self.mesh.take() else { return };
        let transforms = array(e, self.translates).unwrap_or_else(|| Rc::new(vec![0.0; 3]));
        let num = transforms.len() / 3;
        self.num = num;
        let scales = array(e, self.scales);
        let rot_arr = array(e, self.rot);
        let mut matrices = Vec::with_capacity(num * 16);
        for i in 0..num {
            let mut m = glm::translate(&glm::identity(), [at(&transforms, i * 3), at(&transforms, i * 3 + 1), at(&transforms, i * 3 + 2)].map(|v| v as f32));
            if let Some(r) = &rot_arr {
                m = glm::rotate_x(&m, at(r, i * 3) * DEG2RAD);
                m = glm::rotate_y(&m, at(r, i * 3 + 1) * DEG2RAD);
                m = glm::rotate_z(&m, at(r, i * 3 + 2) * DEG2RAD);
            }
            m = match &scales {
                Some(s) if s.len() > i => glm::scale(&m, [at(s, i * 3), at(s, i * 3 + 1), at(s, i * 3 + 2)].map(|v| v as f32)),
                _ => glm::scale(&m, [1.0, 1.0, 1.0]),
            };
            matrices.extend_from_slice(&m);
        }
        // matrixArray.length <= 1 stops rendering
        self.has_matrices = matrices.len() > 1;
        set_num_instances(e, &mut mesh, num as f64);
        mesh.set_instanced(&e.cgl.gl, attribute_slot("instMat").unwrap(), &matrices, 16);
        e.cgl.state.vao = 0;
        self.mesh = Some(mesh);
        self.recalc = false;
    }
}

impl Op for MeshInstancerV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.geom {
            drop_mesh(e, &mut self.mesh);
            if let Some(g) = geometry(e, self.geom) {
                self.mesh = Some(new_mesh(e, &g));
                self.recalc = true;
            }
        } else if [self.rot, self.translates, self.scales].contains(&p) {
            self.recalc = true;
        } else if p == self.do_limit {
            e.ports[self.limit].hidden = !e.bool(self.do_limit);
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.mesh.is_none() {
            return;
        }
        if self.recalc {
            self.setup_array(e);
        }
        if self.recalc || !self.has_matrices {
            return;
        }
        let cur = e.cgl.current_shader();
        if self.shader != Some(cur) {
            self.remove_module(e);
            self.shader = Some(cur);
            let s = &mut e.cgl.shaders[cur];
            if !s.has_define("INSTANCING") {
                let prefix = module_prefix();
                s.add_module(ShaderModule {
                    title: "Ops.Gl.MeshInstancer_v2".into(),
                    name: "MODULE_VERTEX_POSITION".into(),
                    priority: -2,
                    src_head_vert: INSTANCER_V2_HEAD.into(),
                    src_body_vert: INSTANCER_V2_BODY.into(),
                    prefix: prefix.clone(),
                    ..Default::default()
                });
                s.define("INSTANCING", "");
                s.add_uniform(Stage::Undeclared, &format!("{prefix}scale"), UniformValue::F1(1.0));
                self.module = Some(prefix);
            }
        }
        if let Some(prefix) = &self.module {
            let v = e.num(self.scale) as f32;
            e.cgl.shaders[cur].set_uniform(&format!("{prefix}scale"), UniformValue::F1(v));
        }
        let n = if e.bool(self.do_limit) { (self.num as f64).min(e.num(self.limit)) } else { self.num as f64 };
        let mut mesh = self.mesh.take().unwrap();
        set_num_instances(e, &mut mesh, n);
        e.set_num(self.out_num, mesh.instances as f64);
        if mesh.instances > 0 {
            e.cgl.draw(&mesh);
        }
        self.mesh = Some(mesh);
    }
}

// Ops.Gl.RenderGeometry --------------------------------------------------------------------------

struct RenderGeometry {
    geometry: PortId,
    vert_nums: PortId,
    trigger: PortId,
    mesh: Option<Mesh>,
}

pub fn render_geometry(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let geometry = b.in_object("Geometry");
    b.in_bool("Update All", true);
    b.in_bool("Update Face Indices", false);
    b.in_bool("Update Vertices", false);
    b.in_bool("Update Texcoords", false);
    Box::new(RenderGeometry { geometry, vert_nums: b.in_bool("Vertex Numbers", true), trigger: b.out_trigger("trigger"), mesh: None })
}

impl Op for RenderGeometry {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p != self.geometry && p != self.vert_nums {
            return;
        }
        // a new mesh from the geometry; every "Update" option re-uploads the same data
        drop_mesh(e, &mut self.mesh);
        if let Some(g) = geometry(e, self.geometry) {
            let mut mesh = new_mesh(e, &g);
            if !e.bool(self.vert_nums) {
                mesh.set_vertex_attribute(&e.cgl.gl, attribute_slot("attrVertIndex").unwrap(), &[], 1);
            }
            self.mesh = Some(mesh);
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if let Some(mesh) = &self.mesh {
            e.cgl.draw(mesh);
        }
        e.trigger(self.trigger);
    }
}

// Ops.Graphics.Geometry.GeometryUnIndex (formerly Ops.Gl.Geometry.GeometryUnIndex) ---------------

struct GeometryUnIndex {
    geometry: PortId,
    result: PortId,
}

pub fn geometry_unindex(b: &mut Builder) -> Box<dyn Op> {
    Box::new(GeometryUnIndex { geometry: b.in_object("Geometry"), result: b.out_object("Result") })
}

/// geom.copy().unIndex(false, true): one vertex per index, no indices, normals not recalculated
fn unindex(g: &Geometry) -> Geometry {
    let gather = |data: &[f32], size: usize| -> Vec<f32> {
        if data.is_empty() {
            return vec![];
        }
        let mut out = Vec::with_capacity(g.indices.len().div_ceil(3) * 3 * size);
        for i in (0..g.indices.len()).step_by(3) {
            for s in 0..3 {
                for k in 0..size {
                    let v = g.indices.get(i + s).and_then(|&ix| data.get(ix as usize * size + k));
                    out.push(v.copied().unwrap_or(f32::NAN));
                }
            }
        }
        out
    };
    Geometry {
        vertices: gather(&g.vertices, 3),
        tex_coords: gather(&g.tex_coords, 2),
        normals: gather(&g.normals, 3),
        tangents: gather(&g.tangents, 3),
        bitangents: gather(&g.bitangents, 3),
        indices: vec![],
    }
}

impl Op for GeometryUnIndex {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        match geometry(e, self.geometry) {
            Some(g) => {
                // isIndexed(): an empty geometry counts as indexed
                if !g.vertices.is_empty() && g.indices.is_empty() {
                    e.set(self.result, Value::Obj(g));
                } else {
                    e.set(self.result, Value::Obj(Rc::new(unindex(&g))));
                }
            }
            None => e.set(self.result, Value::None),
        }
    }
}

// Ops.Gl.RenderGeometry_v2 ---------------------------------------------------------------------------

struct RenderGeometryV2 {
    geometry: PortId,
    active: PortId,
    vert_nums: PortId,
    trigger: PortId,
    mesh: Option<Mesh>,
    needs_update: bool,
}

pub fn render_geometry_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let geometry = b.in_object("Geometry");
    let active = b.in_bool("Render Mesh", true);
    let vert_nums = b.in_bool("Add Vertex Numbers", true);
    Box::new(RenderGeometryV2 { geometry, active, vert_nums, trigger: b.out_trigger("trigger"), mesh: None, needs_update: true })
}

impl Op for RenderGeometryV2 {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if p == self.geometry || p == self.vert_nums {
            self.needs_update = true;
        }
    }
    fn link_changed(&mut self, _e: &mut Engine, p: PortId) {
        if p == self.geometry {
            self.needs_update = true;
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.needs_update {
            self.needs_update = false;
            drop_mesh(e, &mut self.mesh);
            if let Some(g) = geometry(e, self.geometry) {
                let mut mesh = new_mesh(e, &g);
                if !e.bool(self.vert_nums) {
                    mesh.set_vertex_attribute(&e.cgl.gl, attribute_slot("attrVertIndex").unwrap(), &[], 1);
                }
                self.mesh = Some(mesh);
            }
        }
        if let (Some(mesh), true) = (&self.mesh, e.bool(self.active)) {
            e.cgl.draw(mesh);
        }
        e.trigger(self.trigger);
    }
}

// Ops.Gl.Meshes.SimpleSpline_v2 ----------------------------------------------------------------------

struct SimpleSplineV2 {
    points: PortId,
    num_points: PortId,
    strip: PortId,
    tex_coords: PortId,
    in_tex_coords: PortId,
    vert_cols: PortId,
    next: PortId,
    geom_out: PortId,
    mesh: Option<Mesh>,
    needs_rebuild: bool,
    /// currentTexCoords and the generated texcoord buffer (kept while mode and length stay)
    current_tc: String,
    buf_tc: Vec<f32>,
    /// buff.length (the position buffer)
    len: usize,
}

pub fn simple_spline_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Render");
    let points = b.in_array("Points");
    let num_points = b.in_float("Num Points", 0.0);
    let strip = b.in_bool("Line Strip", true);
    let tex_coords = b.in_string("TexCoords", "0");
    let in_tex_coords = b.in_array("TexCoords Array");
    let vert_cols = b.in_array("Vertex Colors");
    let next = b.out_trigger("Next");
    let geom_out = b.out_object("Geometry");
    // geom.vertices = [0,0,0, 0,0,0, 0,0,0]; outGeom.setRef(geom)
    b.e.set(geom_out, Value::Obj(Rc::new(Geometry { vertices: vec![0.0; 9], ..Default::default() })));
    Box::new(SimpleSplineV2 { points, num_points, strip, tex_coords, in_tex_coords, vert_cols, next, geom_out, mesh: None, needs_rebuild: true, current_tc: String::new(), buf_tc: vec![], len: 0 })
}

impl SimpleSplineV2 {
    fn rebuild(&mut self, e: &mut Engine) {
        let points: Vec<f32> = array(e, self.points).map(|a| a.iter().map(|v| *v as f32).collect()).unwrap_or_default();
        self.len = points.len();
        let n = self.len / 3;
        let num_tc = n * 2;
        let mut g = Geometry { vertices: points.clone(), normals: vec![0.0; self.len], ..Default::default() };
        let mode = e.get(self.tex_coords).as_str().to_string();
        if let Some(tc) = array(e, self.in_tex_coords) {
            g.tex_coords = tc.iter().map(|v| *v as f32).collect();
        } else {
            if self.current_tc != mode || self.buf_tc.len() != num_tc {
                self.current_tc = mode.clone();
                self.buf_tc = vec![0.0; num_tc];
                match mode.as_str() {
                    "0-1" => {
                        for i in (0..num_tc).step_by(2) {
                            self.buf_tc[i] = i as f32 / num_tc as f32;
                            self.buf_tc[i + 1] = 0.5;
                        }
                    }
                    "Fill" => {
                        // idx is incremented before the write (the first pair stays 0); writes past the end are dropped
                        let sizel = ((num_tc / 2) as f64).sqrt();
                        let mut idx = 0;
                        let mut j = 0.0;
                        while j < sizel {
                            let mut i = 0.0;
                            while i < sizel {
                                idx += 1;
                                if idx * 2 + 1 < num_tc {
                                    self.buf_tc[idx * 2] = (i / sizel) as f32;
                                    self.buf_tc[idx * 2 + 1] = (j / sizel) as f32;
                                } else if idx * 2 < num_tc {
                                    self.buf_tc[idx * 2] = (i / sizel) as f32;
                                }
                                i += 1.0;
                            }
                            j += 1.0;
                        }
                    }
                    "Random" => {
                        for v in self.buf_tc.iter_mut() {
                            *v = e.random.next() as f32;
                        }
                    }
                    _ => {}
                }
            }
            g.tex_coords = self.buf_tc.clone();
        }
        drop_mesh(e, &mut self.mesh);
        let mut mesh = new_mesh(e, &g);
        if let Some(vc) = array(e, self.vert_cols) {
            let vc: Vec<f32> = vc.iter().map(|v| *v as f32).collect();
            mesh.set_vertex_attribute(&e.cgl.gl, attribute_slot("attrVertColor").unwrap(), &vc, 4);
        }
        self.mesh = Some(mesh);
        // geom.vertices = points; geom.texCoords = points (sic)
        let out = Geometry { vertices: points.clone(), tex_coords: points, ..Default::default() };
        e.set(self.geom_out, Value::Obj(Rc::new(out)));
        self.needs_rebuild = false;
    }
}

impl Op for SimpleSplineV2 {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if [self.vert_cols, self.in_tex_coords, self.tex_coords, self.num_points, self.points].contains(&p) {
            self.needs_rebuild = true;
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if array(e, self.points).is_none() {
            return;
        }
        if self.needs_rebuild {
            self.rebuild(e);
        }
        let sid = e.cgl.current_shader();
        let prim = e.cgl.shaders[sid].prim;
        e.cgl.shaders[sid].prim = Some(if e.bool(self.strip) { gl::LINE_STRIP } else { 0x0001 });
        let total = (self.len / 3) as i32;
        let np = e.num(self.num_points);
        if let Some(mesh) = &mut self.mesh {
            mesh.set_count(if np <= 0.0 || np.is_nan() { total } else { (np as i32).min(total) });
            if self.len != 0 {
                e.cgl.draw(mesh);
            }
        }
        e.cgl.shaders[sid].prim = prim;
        e.trigger(self.next);
    }
}

// Ops.Graphics.Geometry.ScaleGeometry ------------------------------------------------------------

pub fn scale_geometry(b: &mut Builder) -> Box<dyn Op> {
    use super::mathx::{func, Ev, P::*};
    let ports = [O("Geometry"), S("Method", "Factor"), F("Scale", 1.0), F("Multiply X", 1.0), F("Multiply Y", 1.0), F("Multiply Z", 1.0), OO("Result")];
    func(b, &ports, false, |c, ev| {
        if !matches!(ev, Ev::Change(_)) {
            return;
        }
        let Some(old) = geometry(c.e, c.port(0)) else {
            return c.setv(6, Value::None);
        };
        let mut s = c.n(2);
        let meth = c.s(1);
        if let Some(axis) = ["Target Size X", "Target Size Y", "Target Size Z"].iter().position(|m| *m == meth) {
            // CGL.BoundingBox: size = max - min of the vertices
            let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
            for v in old.vertices.iter().skip(axis).step_by(3) {
                lo = lo.min(*v as f64);
                hi = hi.max(*v as f64);
            }
            let size = if lo.is_finite() { hi - lo } else { 0.0 };
            s /= size;
        }
        let m = [s * c.n(3), s * c.n(4), s * c.n(5)];
        let mut g = (*old).clone();
        for (i, v) in g.vertices.iter_mut().enumerate() {
            *v = (*v as f64 * m[i % 3]) as f32;
        }
        c.setv(6, Value::Obj(Rc::new(g)));
    })
}
