//! Physically based rendering: Ops.Gl.Pbr.PbrEnvironmentLight (image based lighting from an RGBE
//! equirectangular map: BRDF LUT, diffuse irradiance and pre-filtered specular cubemaps, made once when
//! the inputs change) and the PBR materials.
//!
//! WebGL zero-fills new textures and renderbuffers (depth: 1.0); native GL leaves them undefined. The
//! environment passes draw into fresh targets without clearing (with cables' default blending on), so
//! every face is cleared to (0, 0, 0, 0) / depth 1 before it is drawn.

use super::framebuffer::Framebuffer2;
use crate::cgl::{Geometry, Mesh, PbrEnv, Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::gl::{self, Gl, GLuint};
use crate::glm;
use crate::texture::{Filter, PixelFormat, Texture, Wrap};
use std::rc::Rc;

const IRRADIANCE_VERT: &str = include_str!("../../shaders/ops/Ops.Gl.Pbr.PbrEnvironmentLight/att_irradiance.vert");
const IRRADIANCE_FRAG: &str = include_str!("../../shaders/ops/Ops.Gl.Pbr.PbrEnvironmentLight/att_irradiance.frag");
const PREFILTERING_VERT: &str = include_str!("../../shaders/ops/Ops.Gl.Pbr.PbrEnvironmentLight/att_prefiltering.vert");
const PREFILTERING_FRAG: &str = include_str!("../../shaders/ops/Ops.Gl.Pbr.PbrEnvironmentLight/att_prefiltering.frag");
const IBLLUT_VERT: &str = include_str!("../../shaders/ops/Ops.Gl.Pbr.PbrEnvironmentLight/att_IBLLUT.vert");
const IBLLUT_FRAG: &str = include_str!("../../shaders/ops/Ops.Gl.Pbr.PbrEnvironmentLight/att_IBLLUT.frag");

/// Math.log(size) * 1.44269504088896340736 as JavaScript computes it (64 -> 5.999.., so 1 + floor = 6)
fn mip_levels(size: f64) -> f64 {
    1.0 + (size.ln() * 1.442_695_040_888_963_4).floor()
}

/// Clears the bound target as WebGL's lazy initialisation would have: colour 0, depth 1.
fn clear_like_new(e: &mut Engine) {
    e.cgl.push_depth_write(true);
    e.cgl.clear(0.0, 0.0, 0.0, 0.0, true);
    e.cgl.pop_depth_write();
}

// ---------------------------------------------------------------------------------------------
// CGL.CubemapFramebuffer (RGBA8 cubemap texture, DEPTH_COMPONENT16 renderbuffer), "clear": false

/// face, lookAt direction, up (cubemapProperties)
const FACES: [([f64; 3], [f64; 3]); 6] = [
    ([1.0, 0.0, 0.0], [0.0, -1.0, 0.0]),
    ([-1.0, 0.0, 0.0], [0.0, -1.0, 0.0]),
    ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
    ([0.0, -1.0, 0.0], [0.0, 0.0, -1.0]),
    ([0.0, 0.0, 1.0], [0.0, -1.0, 0.0]),
    ([0.0, 0.0, -1.0], [0.0, -1.0, 0.0]),
];

struct CubemapFb {
    gl: Gl,
    fb: GLuint,
    depth_rb: GLuint,
    tex: Rc<Texture>,
    size: i32,
    filter: Filter,
    wrap: Wrap,
}

impl Drop for CubemapFb {
    fn drop(&mut self) {
        self.delete_buffers();
    }
}

impl CubemapFb {
    fn new(g: &Gl, size: f64, filter: Filter, wrap: Wrap) -> CubemapFb {
        let mut c = CubemapFb { gl: *g, fb: 0, depth_rb: 0, tex: Texture::new_cube(g, 8, filter, wrap), size: 8, filter, wrap };
        c.set_size(size);
        c
    }

    fn delete_buffers(&mut self) {
        unsafe {
            if self.fb != 0 {
                (self.gl.DeleteFramebuffers)(1, &self.fb);
                (self.gl.DeleteRenderbuffers)(1, &self.depth_rb);
            }
        }
        self.fb = 0;
    }

    /// setSize: a new framebuffer, depth renderbuffer and cubemap texture
    fn set_size(&mut self, size: f64) {
        self.delete_buffers();
        let s = size.floor() as i32;
        // CubemapTexture.setSize: a size <= 0 becomes 8
        let tex_size = if s <= 0 { 8 } else { s };
        self.size = s.max(1);
        self.tex = Texture::new_cube(&self.gl, tex_size, self.filter, self.wrap);
        let g = self.gl;
        unsafe {
            (g.GenFramebuffers)(1, &mut self.fb);
            (g.GenRenderbuffers)(1, &mut self.depth_rb);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, self.fb);
            (g.BindRenderbuffer)(gl::RENDERBUFFER, self.depth_rb);
            (g.RenderbufferStorage)(gl::RENDERBUFFER, gl::DEPTH_COMPONENT16, self.size, self.size);
            (g.FramebufferRenderbuffer)(gl::FRAMEBUFFER, gl::DEPTH_ATTACHMENT, gl::RENDERBUFFER, self.depth_rb);
            (g.BindRenderbuffer)(gl::RENDERBUFFER, 0);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, 0);
        }
    }

    fn render_start(&self, e: &mut Engine) {
        e.cgl.push_framebuffer(self.fb);
        e.cgl.push_viewport(0, 0, self.size, self.size);
    }

    /// renderStartCubemapFace .. renderEndCubemapFace around `draw`: the face as colour attachment,
    /// camera at the origin looking along the face direction, 90 degree perspective
    fn render_face(&self, e: &mut Engine, i: usize, draw: impl FnOnce(&mut Engine)) {
        e.cgl.push_model_matrix();
        e.cgl.push_view_matrix();
        e.cgl.push_p_matrix();
        unsafe {
            (self.gl.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_CUBE_MAP_POSITIVE_X + i as u32, self.tex.tex, 0);
            (self.gl.FramebufferRenderbuffer)(gl::FRAMEBUFFER, gl::DEPTH_ATTACHMENT, gl::RENDERBUFFER, self.depth_rb);
        }
        clear_like_new(e);
        let (dir, up) = FACES[i];
        e.cgl.set_model(glm::identity());
        e.cgl.set_view(super::camera::look_at([0.0; 3], dir, up));
        e.cgl.set_projection(glm::perspective(std::f64::consts::PI / 180.0 * 90.0, 1.0, 0.1, 1000.0));
        draw(e);
        e.cgl.pop_p_matrix();
        e.cgl.pop_model_matrix();
        e.cgl.pop_view_matrix();
    }

    fn render_end(&self, e: &mut Engine) {
        e.cgl.pop_framebuffer();
        e.cgl.pop_viewport();
        if self.filter == Filter::Mipmap {
            self.tex.update_mipmap();
            unsafe { (self.gl.BindTexture)(gl::TEXTURE_CUBE_MAP, 0) };
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Ops.Gl.Pbr.PbrEnvironmentLight

/// the "unit cube" geometry (36 unindexed vertices)
const UNIT_CUBE: [f32; 108] = [
    -1.0, 1.0, -1.0, -1.0, -1.0, -1.0, 1.0, -1.0, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, -1.0, -1.0, 1.0, -1.0, //
    -1.0, -1.0, 1.0, -1.0, -1.0, -1.0, -1.0, 1.0, -1.0, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, -1.0, -1.0, 1.0, //
    1.0, -1.0, -1.0, 1.0, -1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, -1.0, 1.0, -1.0, -1.0, //
    -1.0, -1.0, 1.0, -1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, -1.0, 1.0, -1.0, -1.0, 1.0, //
    -1.0, 1.0, -1.0, 1.0, 1.0, -1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, -1.0, 1.0, 1.0, -1.0, 1.0, -1.0, //
    -1.0, -1.0, -1.0, -1.0, -1.0, 1.0, 1.0, -1.0, -1.0, 1.0, -1.0, -1.0, -1.0, -1.0, 1.0, 1.0, -1.0, 1.0,
];

struct PbrEnvironmentLight {
    intensity: PortId,
    env: PortId,
    irr_size: PortId,
    pre_size: PortId,
    lut_size: PortId,
    force8bit: PortId,
    no_rgbe: PortId,
    rotation: PortId,
    parallax: PortId,
    origin: [PortId; 3],
    box_min: [PortId; 3],
    box_max: [PortId; 3],
    next: PortId,
    out_lut: PortId,
    out_irr: PortId,
    out_pre: PortId,
    out_mips: PortId,
    irr_shader: ShaderId,
    pre_shader: ShaderId,
    lut_shader: ShaderId,
    cube: Option<Mesh>,
    rect: Option<Mesh>,
    irr_fb: Option<CubemapFb>,
    pre_fb: Option<CubemapFb>,
    lut_fb: Option<Framebuffer2>,
    irr_changed: bool,
    pre_changed: bool,
    lut_changed: bool,
}

pub fn pbr_environment_light(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let intensity = b.in_float("Intensity", 1.0);
    let env = b.in_texture("RGBE Environment map");
    let irr_size = b.in_float("Size Irradiance map", 64.0);
    let pre_size = b.in_float("Size pre-filtered environment", 128.0);
    let lut_size = b.in_float("Size IBL LUT", 256.0);
    let force8bit = b.in_bool("Force 8bit IBL", true);
    let no_rgbe = b.in_bool("Environment map does not contain RGBE data", false);
    let rotation = b.in_float("Rotation", 0.0);
    let parallax = b.in_bool("Use parallax correction", false);
    let origin = [b.in_float("center X", 0.0), b.in_float("center Y", 1.8), b.in_float("center Z", 0.0)];
    let box_min = [b.in_float("Box min X", -1.0), b.in_float("Box min Y", -1.0), b.in_float("Box min Z", -1.0)];
    let box_max = [b.in_float("Box max X", 1.0), b.in_float("Box max Y", 1.0), b.in_float("Box max Z", 1.0)];
    let next = b.out_trigger("next");
    let out_lut = b.out_texture("IBL LUT");
    let out_irr = b.out_texture("cubemap (diffuse irradiance)");
    let out_pre = b.out_texture("cubemap (pre-filtered environment map)");
    let out_mips = b.out_number("Number of Pre-filtered mip levels");

    let modules = ["MODULE_VERTEX_POSITION", "MODULE_COLOR", "MODULE_BEGIN_FRAG"];
    let mut irr = Shader::new("IrradianceShader", IRRADIANCE_VERT, IRRADIANCE_FRAG);
    irr.set_modules(&modules);
    irr.add_uniform(Stage::Undeclared, "EquiCubemap", UniformValue::Tex(0));
    irr.add_uniform(Stage::Undeclared, "filteringInfo", UniformValue::F2([0.0; 2]));
    irr.add_uniform(Stage::Undeclared, "rotation", UniformValue::F1(0.0));
    let mut pre = Shader::new("PrefilteringShader", PREFILTERING_VERT, PREFILTERING_FRAG);
    pre.set_modules(&modules);
    pre.add_uniform(Stage::Undeclared, "EquiCubemap", UniformValue::Tex(0));
    pre.add_uniform(Stage::Undeclared, "roughness", UniformValue::F1(0.0));
    pre.add_uniform(Stage::Undeclared, "rotation", UniformValue::F1(0.0));
    pre.add_uniform(Stage::Undeclared, "filteringInfo", UniformValue::F2([0.0; 2]));
    let mut lut = Shader::new("IBLLUTShader", IBLLUT_VERT, IBLLUT_FRAG);
    lut.set_modules(&modules);
    Box::new(PbrEnvironmentLight {
        intensity,
        env,
        irr_size,
        pre_size,
        lut_size,
        force8bit,
        no_rgbe,
        rotation,
        parallax,
        origin,
        box_min,
        box_max,
        next,
        out_lut,
        out_irr,
        out_pre,
        out_mips,
        irr_shader: b.e.cgl.add_shader(irr),
        pre_shader: b.e.cgl.add_shader(pre),
        lut_shader: b.e.cgl.add_shader(lut),
        cube: None,
        rect: None,
        irr_fb: None,
        pre_fb: None,
        lut_fb: None,
        irr_changed: true,
        pre_changed: true,
        lut_changed: true,
    })
}

impl PbrEnvironmentLight {
    fn draw(e: &mut Engine, shader: ShaderId, mesh: &Mesh) {
        e.cgl.push_shader(shader);
        e.cgl.draw(mesh);
        e.cgl.pop_shader();
    }

    /// computeIBLLUT: the BRDF integration map on a fullscreen rectangle
    fn compute_lut(&mut self, e: &mut Engine) {
        let size = e.num(self.lut_size) as i32;
        let format = if e.bool(self.force8bit) { PixelFormat::Rgba8 } else { PixelFormat::Rgba16F }; // RG16F
        let fb = Framebuffer2::new(&e.cgl.gl, size, size, format, 0, Filter::Linear, Wrap::ClampToEdge, true, true);
        if self.rect.is_none() {
            self.rect = Some(super::text::simple_rect(e));
        }
        fb.render_start(e);
        Self::draw(e, self.lut_shader, self.rect.as_ref().unwrap());
        fb.render_end(e);
        e.set_texture(self.out_lut, Some(fb.color.clone()));
        self.lut_fb = Some(fb);
    }

    fn cube_mesh(&mut self, e: &mut Engine) {
        if self.cube.is_none() {
            let g = Geometry { vertices: UNIT_CUBE.to_vec(), ..Default::default() };
            self.cube = Some(Mesh::new(&e.cgl.gl, &g));
            e.cgl.state.vao = 0;
        }
    }

    /// capturePrefilteredCubemap: per mip level a capture cubemap of that size, drawn with roughness
    /// mip / (levels - 1) and copied (copyTexImage2D) into the mip level of the result
    fn capture_prefiltered(&mut self, e: &mut Engine, env: Rc<Texture>) {
        let size = e.num(self.pre_size);
        self.cube_mesh(e);
        let g = e.cgl.gl;
        let mut capture = CubemapFb::new(&g, size, Filter::Linear, Wrap::ClampToEdge);
        let result = CubemapFb::new(&g, size, Filter::Mipmap, Wrap::ClampToEdge);
        let levels = mip_levels(size);
        e.set_num(self.out_mips, levels);
        let rot = (e.num(self.rotation) / 360.0) as f32;
        {
            let s = &mut e.cgl.shaders[self.pre_shader];
            s.set_uniform("filteringInfo", UniformValue::F2([size as f32, levels as f32]));
            s.set_uniform("rotation", UniformValue::F1(rot));
            s.pop_textures();
            s.push_texture("EquiCubemap", env);
        }
        let cube = self.cube.take().unwrap();
        let mut mip = 0;
        while mip as f64 <= levels {
            let mip_size = size * 0.5f64.powi(mip);
            let roughness = mip as f64 / (levels - 1.0);
            e.cgl.shaders[self.pre_shader].set_uniform("roughness", UniformValue::F1(roughness as f32));
            capture.set_size(mip_size);
            capture.render_start(e);
            for i in 0..6 {
                capture.render_face(e, i, |e| {
                    Self::draw(e, self.pre_shader, &cube);
                    unsafe {
                        (g.BindTexture)(gl::TEXTURE_CUBE_MAP, result.tex.tex);
                        let s = mip_size as i32;
                        (g.CopyTexImage2D)(gl::TEXTURE_CUBE_MAP_POSITIVE_X + i as u32, mip, gl::RGBA8, 0, 0, s, s, 0);
                    }
                });
            }
            capture.render_end(e);
            mip += 1;
        }
        self.cube = Some(cube);
        unsafe {
            (g.ActiveTexture)(gl::TEXTURE0);
            (g.BindTexture)(gl::TEXTURE_CUBE_MAP, 0);
        }
        e.cgl.set_texture(0, 0);
        e.set_texture(self.out_pre, Some(result.tex.clone()));
        self.pre_fb = Some(result);
    }

    /// captureIrradianceCubemap
    fn capture_irradiance(&mut self, e: &mut Engine, env: Rc<Texture>) {
        let size = e.num(self.irr_size);
        self.cube_mesh(e);
        let fb = CubemapFb::new(&e.cgl.gl, size, Filter::Nearest, Wrap::ClampToEdge);
        let rot = (e.num(self.rotation) / 360.0) as f32;
        {
            let s = &mut e.cgl.shaders[self.irr_shader];
            s.set_uniform("filteringInfo", UniformValue::F2([size as f32, mip_levels(size) as f32]));
            s.set_uniform("rotation", UniformValue::F1(rot));
            s.pop_textures();
            s.push_texture("EquiCubemap", env);
        }
        let cube = self.cube.take().unwrap();
        fb.render_start(e);
        for i in 0..6 {
            fb.render_face(e, i, |e| Self::draw(e, self.irr_shader, &cube));
        }
        fb.render_end(e);
        self.cube = Some(cube);
        e.set_texture(self.out_irr, Some(fb.tex.clone()));
        self.irr_fb = Some(fb);
    }
}

impl Op for PbrEnvironmentLight {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.irr_size {
            self.irr_changed = true;
        } else if p == self.pre_size {
            self.pre_changed = true;
        } else if p == self.lut_size || p == self.force8bit {
            self.lut_changed = true;
        } else if p == self.no_rgbe {
            // toggleDefine(name, port): the port object is truthy, so any change defines it
            for s in [self.irr_shader, self.pre_shader] {
                e.cgl.shaders[s].toggle_define("DONT_USE_RGBE_CUBEMAPS", true);
            }
            self.irr_changed = true;
            self.pre_changed = true;
        } else if p == self.rotation {
            // a new environment texture alone does not recapture (no onChange in the JS)
            self.irr_changed = true;
            self.pre_changed = true;
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let Some(env) = e.texture(self.env) else {
            return e.trigger(self.next);
        };
        if self.lut_changed {
            self.compute_lut(e);
            self.lut_changed = false;
        }
        if self.pre_changed {
            self.capture_prefiltered(e, env.clone());
            self.pre_changed = false;
        }
        if self.irr_changed {
            self.capture_irradiance(e, env);
            self.irr_changed = false;
        }
        let f3 = |p: [PortId; 3]| p.map(|p| e.num(p) as f32);
        let entry = PbrEnv {
            lut: self.lut_fb.as_ref().unwrap().color.clone(),
            irradiance: self.irr_fb.as_ref().unwrap().tex.clone(),
            prefiltered: self.pre_fb.as_ref().unwrap().tex.clone(),
            mip_levels: e.num(self.out_mips),
            intensity: e.num(self.intensity),
            parallax: e.bool(self.parallax),
            origin: f3(self.origin),
            box_min: f3(self.box_min),
            box_max: f3(self.box_max),
        };
        e.cgl.pbr_env_stack.push(entry);
        e.trigger(self.next);
        e.cgl.pbr_env_stack.pop();
    }
}

// ---------------------------------------------------------------------------------------------
// Ops.Gl.Pbr.PbrMaterial, PbrMaterial_v2, PbrMaterial_v3
//
// One port of the three: v2 splits the AORM texture into Occlusion and Roughness/Metallic (and adds
// "Lightmap AO only", drops "Gamma encoded"); v3 replaces "Emission Intensity" with an emissive colour and
// strength. Uniforms bound to ports follow the port on change, as CGL.Uniform with a port does (so a value
// set directly, e.g. by a glTF material, stays until the port changes).

mod pbr_src {
    pub const VERT: [&str; 3] = [
        include_str!("../../shaders/ops/Ops.Gl.Pbr.PbrMaterial/att_BasicPBR.vert"),
        include_str!("../../shaders/ops/Ops.Gl.Pbr.PbrMaterial_v2/att_BasicPBR.vert"),
        include_str!("../../shaders/ops/Ops.Gl.Pbr.PbrMaterial_v3/att_BasicPBR.vert"),
    ];
    pub const FRAG: [&str; 3] = [
        include_str!("../../shaders/ops/Ops.Gl.Pbr.PbrMaterial/att_BasicPBR.frag"),
        include_str!("../../shaders/ops/Ops.Gl.Pbr.PbrMaterial_v2/att_BasicPBR.frag"),
        include_str!("../../shaders/ops/Ops.Gl.Pbr.PbrMaterial_v3/att_BasicPBR.frag"),
    ];
    pub const LIGHT_INCLUDES: [&str; 3] = [
        include_str!("../../shaders/ops/Ops.Gl.Pbr.PbrMaterial/att_light_includes.frag"),
        include_str!("../../shaders/ops/Ops.Gl.Pbr.PbrMaterial_v2/att_light_includes.frag"),
        include_str!("../../shaders/ops/Ops.Gl.Pbr.PbrMaterial_v3/att_light_includes.frag"),
    ];
    pub const LIGHT_HEAD: &str = include_str!("../../shaders/ops/Ops.Gl.Pbr.PbrMaterial/att_light_head.frag");
    pub const BODY_POINT: [&str; 3] = [
        include_str!("../../shaders/ops/Ops.Gl.Pbr.PbrMaterial/att_light_body_point.frag"),
        include_str!("../../shaders/ops/Ops.Gl.Pbr.PbrMaterial_v2/att_light_body_point.frag"),
        include_str!("../../shaders/ops/Ops.Gl.Pbr.PbrMaterial_v3/att_light_body_point.frag"),
    ];
    pub const BODY_DIRECTIONAL: [&str; 3] = [
        include_str!("../../shaders/ops/Ops.Gl.Pbr.PbrMaterial/att_light_body_directional.frag"),
        include_str!("../../shaders/ops/Ops.Gl.Pbr.PbrMaterial_v2/att_light_body_directional.frag"),
        include_str!("../../shaders/ops/Ops.Gl.Pbr.PbrMaterial_v3/att_light_body_directional.frag"),
    ];
    pub const BODY_SPOT: [&str; 3] = [
        include_str!("../../shaders/ops/Ops.Gl.Pbr.PbrMaterial/att_light_body_spot.frag"),
        include_str!("../../shaders/ops/Ops.Gl.Pbr.PbrMaterial_v2/att_light_body_spot.frag"),
        include_str!("../../shaders/ops/Ops.Gl.Pbr.PbrMaterial_v3/att_light_body_spot.frag"),
    ];
}

/// A uniform that follows one or more ports
struct Bound {
    name: &'static str,
    ports: Vec<PortId>,
}

struct PbrMaterial {
    /// 0, 1, 2 for v1, v2, v3
    v: usize,
    shader: ShaderId,
    next: PortId,
    bound: Vec<Bound>,
    alpha_mode: PortId,
    use_cc: PortId,
    use_nm_cc: PortId,
    tex_cc_normal: PortId,
    use_thin_film: PortId,
    tonemapping: PortId,
    toggle_gr: PortId,
    toggle_nmgr: PortId,
    use_vcol: PortId,
    vcol_mode: PortId,
    optimized_height: PortId,
    double_sided: PortId,
    tex_lut: PortId,
    tex_irradiance: PortId,
    tex_prefiltered: PortId,
    mip_levels: PortId,
    tex_albedo: PortId,
    /// v1: AORM; v2/v3: Occlusion, Roughness/Metallic
    tex_aorm: PortId,
    tex_rm: Option<PortId>,
    tex_normal: PortId,
    tex_emission: PortId,
    tex_height: PortId,
    lightmap: PortId,
    tex_thin_film: PortId,
    lightmap_rgbe: PortId,
    lightmap_ao: Option<PortId>,
    mul_albedo: PortId,
    flip: PortId,
    gamma: Option<PortId>,
    /// the light types the shader source was built for (None: never built for a light stack)
    built_for: Option<Vec<&'static str>>,
}

pub fn pbr_material(b: &mut Builder) -> Box<dyn Op> {
    pbr_material_v(b, 0)
}
pub fn pbr_material_v2(b: &mut Builder) -> Box<dyn Op> {
    pbr_material_v(b, 1)
}
pub fn pbr_material_v3(b: &mut Builder) -> Box<dyn Op> {
    pbr_material_v(b, 2)
}

fn pbr_material_v(b: &mut Builder, v: usize) -> Box<dyn Op> {
    b.in_trigger("render");
    let (r, g, bl) = (b.random(), b.random(), b.random());
    let rgba = [b.in_float("R", r), b.in_float("G", g), b.in_float("B", bl), b.in_float("A", 1.0)];
    let roughness = b.in_float("Roughness", 0.5);
    let metalness = b.in_float("Metalness", 0.0);
    let alpha_mode = b.in_string("Alpha Mode", "Blend");
    let use_cc = b.in_bool("Use Clear Coat", false);
    let cc_intensity = b.in_float("Clear Coat Intensity", 1.0);
    let cc_roughness = b.in_float("Clear Coat Roughness", 0.5);
    let use_nm_cc = b.in_bool("Use Normal map for Clear Coat", false);
    let tex_cc_normal = b.in_texture("Clear Coat Normal map");
    let use_thin_film = b.in_bool("Use Thin Film", false);
    let tf_intensity = b.in_float("Thin Film Intensity", 1.0);
    let tf_ior = b.in_float("Thin Film IOR", 1.3);
    let tf_thickness = b.in_float("Thin Film Thickness (nm)", 600.0);
    let tf_min = b.in_float("Thickness Tex Min", 300.0);
    let tf_max = b.in_float("Thickness Tex Max", 600.0);
    let tonemapping = b.in_string("Tonemapping", "sRGB");
    let exposure = b.in_float("Exposure", 1.0);
    let mut emission_bound = vec![];
    let mut tex_emission = None;
    if v < 2 {
        let i = b.in_float("Emission Intensity", 1.0);
        emission_bound.push(Bound { name: "_EmissionIntensity", ports: vec![i] });
    } else {
        let c = [b.in_float("Emissive R", 0.0), b.in_float("Emissive G", 0.0), b.in_float("Emissive B", 0.0)];
        let s = b.in_float("Emissive Strength", 1.0);
        tex_emission = Some(b.in_texture("Emission"));
        emission_bound.push(Bound { name: "_EmissiveColor", ports: c.to_vec() });
        emission_bound.push(Bound { name: "_EmissiveStrength", ports: vec![s] });
    }
    let toggle_gr = b.in_bool("Disable geometric roughness", false);
    let toggle_nmgr = b.in_bool("Use roughness from normal map", false);
    let use_vcol = b.in_bool("Use Vertex Colours", false);
    let vcol_mode = b.in_string("Vertex Colour Mode", "colour");
    let height_depth = b.in_float("Height Intensity", 1.0);
    let optimized_height = b.in_bool("Faster heightmapping", false);
    let double_sided = b.in_bool("Double Sided", false);
    let tex_lut = b.in_texture("IBL LUT");
    let tex_irradiance = b.in_texture("Diffuse Irradiance");
    let tex_prefiltered = b.in_texture("Pre-filtered envmap");
    let mip_levels = b.in_float("Num mip levels", 0.0);
    let tex_albedo = b.in_texture("Albedo");
    let (tex_aorm, tex_rm) = if v == 0 { (b.in_texture("AORM"), None) } else { (b.in_texture("Occlusion"), Some(b.in_texture("Roughness/Metallic"))) };
    let tex_normal = b.in_texture("Normal map");
    let tex_emission = tex_emission.unwrap_or_else(|| b.in_texture("Emission"));
    let tex_height = b.in_texture("Height");
    let lightmap = b.in_texture("Lightmap");
    let tex_thin_film = b.in_texture("Thin Film");
    let diffuse_i = b.in_float("Diffuse Intensity", 1.0);
    let specular_i = b.in_float("Specular Intensity", 1.0);
    let lightmap_rgbe = b.in_bool("Lightmap is RGBE", false);
    let lightmap_ao = (v > 0).then(|| b.in_bool("Lightmap AO only", false));
    let lightmap_i = b.in_float("Lightmap Intensity", 1.0);
    let tex_trans = [b.in_float("Texture RepeatX", 1.0), b.in_float("Texture RepeatY", 1.0), b.in_float("Texture Offset X", 0.0), b.in_float("Texture Offset Y", 0.0)];
    let mul_albedo = b.in_bool("Multiply Texture Color", false);
    let flip = b.in_bool("Flip Textures", false);
    let gamma = (v == 0).then(|| b.in_bool("Gamma encoded", false));
    let next = b.out_trigger("Next");
    let out_shader = b.out_object("Shader");

    let mut bound = vec![
        Bound { name: "tonemappingExposure", ports: vec![exposure] },
        Bound { name: "diffuseIntensity", ports: vec![diffuse_i] },
        Bound { name: "specularIntensity", ports: vec![specular_i] },
        Bound { name: "lightmapIntensity", ports: vec![lightmap_i] },
        Bound { name: "_Albedo", ports: rgba.to_vec() },
        Bound { name: "_Roughness", ports: vec![roughness] },
        Bound { name: "_Metalness", ports: vec![metalness] },
        Bound { name: "_HeightDepth", ports: vec![height_depth] },
        Bound { name: "_ClearCoatIntensity", ports: vec![cc_intensity] },
        Bound { name: "_ClearCoatRoughness", ports: vec![cc_roughness] },
    ];
    bound.extend(emission_bound);
    bound.extend([
        Bound { name: "_ThinFilmIntensity", ports: vec![tf_intensity] },
        Bound { name: "_ThinFilmIOR", ports: vec![tf_ior] },
        Bound { name: "_ThinFilmThickness", ports: vec![tf_thickness] },
        Bound { name: "_TFThicknessTexMin", ports: vec![tf_min] },
        Bound { name: "_TFThicknessTexMax", ports: vec![tf_max] },
        Bound { name: "texTransform", ports: tex_trans.to_vec() },
    ]);

    let mut s = Shader::new("PBRShader", pbr_src::VERT[v], &pbr_src::FRAG[v].replace("{{PBR_FRAGMENT_HEAD}}", "").replace("{{PBR_FRAGMENT_BODY}}", ""));
    s.set_modules(&["MODULE_VERTEX_POSITION", "MODULE_COLOR", "MODULE_BEGIN_FRAG", "MODULE_VERTEX_MODELVIEW"]);
    let mut textures = vec!["_AlbedoMap"];
    if v == 0 {
        textures.push("_AORMMap");
    } else {
        textures.extend(["_AOMap", "_RMMap"]);
    }
    textures.extend(["_NormalMap", "_EmissionMap", "_CCNormalMap", "IBL_BRDF_LUT", "_irradiance", "_prefilteredEnvironmentColour", "_HeightMap", "_Lightmap", "_ThinFilmMap"]);
    for t in textures {
        // "tc" cube uniforms start at 1 (new CGL.Uniform(.., "tc", name, 1))
        let unit = if t.starts_with("_irr") || t.starts_with("_pre") { 1 } else { 0 };
        s.add_uniform(Stage::Undeclared, t, UniformValue::Tex(unit));
    }
    s.add_uniform(Stage::Undeclared, "MAX_REFLECTION_LOD", UniformValue::F1(0.0));
    s.add_uniform(Stage::Undeclared, "envIntensity", UniformValue::F1(1.0));
    s.add_uniform(Stage::Undeclared, "_Unlit", UniformValue::F1(0.0));
    s.add_uniform(Stage::Undeclared, "_PCOrigin", UniformValue::F3([0.0; 3]));
    s.add_uniform(Stage::Undeclared, "_PCboxMin", UniformValue::F3([-1.0; 3]));
    s.add_uniform(Stage::Undeclared, "_PCboxMax", UniformValue::F3([1.0; 3]));
    s.gltf_props = [Some("_Albedo"), Some("_Metalness"), Some("_Roughness")];
    // PBRShader.materialPropUniforms (v1: occlusion is the lightmap uniform; v2 stores the Emission port,
    // which counts as present but only v3 has an emissive colour)
    s.mat_props = Some(crate::cgl::MatPropUniforms {
        diffuse_color: Some("_Albedo"),
        pbr_metalness: Some("_Metalness"),
        pbr_roughness: Some("_Roughness"),
        diffuse_texture: Some("_AlbedoMap"),
        metal_roughness_texture: Some(if v == 0 { "_AORMMap" } else { "_RMMap" }),
        occlusion_texture: Some(if v == 0 { "_Lightmap" } else { "_AOMap" }),
        lightmap_texture: Some("_Lightmap"),
        normal_texture: Some("_NormalMap"),
        emission_texture: (v == 2).then_some("_EmissionMap"),
        emissive_color: (v == 2).then_some("_EmissiveColor"),
        emissive_strength: (v == 2).then_some("_EmissiveStrength"),
        unlit: Some("_Unlit"),
        tex_transform: Some("texTransform"),
    });
    let shader = b.e.cgl.add_shader(s);
    // buildShader() at construction: shaderOut.setRef(PBRShader)
    b.e.set_shader(out_shader, shader);
    let op = PbrMaterial {
        v,
        shader,
        next,
        bound,
        alpha_mode,
        use_cc,
        use_nm_cc,
        tex_cc_normal,
        use_thin_film,
        tonemapping,
        toggle_gr,
        toggle_nmgr,
        use_vcol,
        vcol_mode,
        optimized_height,
        double_sided,
        tex_lut,
        tex_irradiance,
        tex_prefiltered,
        mip_levels,
        tex_albedo,
        tex_aorm,
        tex_rm,
        tex_normal,
        tex_emission,
        tex_height,
        lightmap,
        tex_thin_film,
        lightmap_rgbe,
        lightmap_ao,
        mul_albedo,
        flip,
        gamma,
        built_for: None,
    };
    for i in 0..op.bound.len() {
        op.sync_bound(b.e, i);
    }
    op.update_defines(b.e);
    Box::new(op)
}

impl PbrMaterial {
    fn sync_bound(&self, e: &mut Engine, i: usize) {
        let bd = &self.bound[i];
        let v: Vec<f32> = bd.ports.iter().map(|p| e.num(*p) as f32).collect();
        let val = match v.len() {
            1 => UniformValue::F1(v[0]),
            3 => UniformValue::F3([v[0], v[1], v[2]]),
            _ => UniformValue::F4([v[0], v[1], v[2], v[3]]),
        };
        let s = &mut e.cgl.shaders[self.shader];
        s.set_or_add_uniform(bd.name, val);
    }

    fn update_defines(&self, e: &mut Engine) {
        let has = |p: PortId| e.texture(p).is_some();
        let linked = |p: PortId| e.is_linked(p);
        let vcol = e.get(self.vcol_mode).as_str();
        let alpha = e.get(self.alpha_mode).as_str();
        let tone = e.get(self.tonemapping).as_str();
        let use_vcol = e.bool(self.use_vcol);
        let mut d: Vec<(&str, bool)> = vec![
            ("MUL_ALBEDO", e.bool(self.mul_albedo)),
            ("DOUBLE_SIDED", e.bool(self.double_sided)),
            ("USE_OPTIMIZED_HEIGHT", e.bool(self.optimized_height)),
            ("USE_CLEAR_COAT", e.bool(self.use_cc)),
            ("USE_NORMAL_MAP_FOR_CC", e.bool(self.use_nm_cc)),
            ("USE_CC_NORMAL_MAP", linked(self.tex_cc_normal)),
            ("LIGHTMAP_IS_RGBE", e.bool(self.lightmap_rgbe)),
        ];
        if let Some(p) = self.lightmap_ao {
            d.push(("LIGHTMAP_IS_AO", e.bool(p)));
        }
        d.extend([
            ("USE_LIGHTMAP", linked(self.lightmap) || vcol == "lightmap"),
            ("USE_NORMAL_TEX", linked(self.tex_normal)),
            ("USE_HEIGHT_TEX", linked(self.tex_height)),
            ("DONT_USE_NMGR", e.bool(self.toggle_nmgr)),
            ("DONT_USE_GR", e.bool(self.toggle_gr)),
            ("USE_THIN_FILM", e.bool(self.use_thin_film)),
            ("USE_EMISSION", has(self.tex_emission)),
            ("USE_THIN_FILM_MAP", has(self.tex_thin_film)),
            ("FLIP_TEX", e.bool(self.flip)),
        ]);
        if let Some(p) = self.gamma {
            d.push(("GAMMAENC", e.bool(p)));
        }
        d.extend([
            ("VCOL_COLOUR", vcol == "colour"),
            ("VCOL_AORM", vcol == "AORM"),
            ("VCOL_AO", vcol == "AO"),
            ("VCOL_R", vcol == "R"),
            ("VCOL_M", vcol == "M"),
            ("VCOL_LIGHTMAP", vcol == "lightmap"),
            ("USE_ALBEDO_TEX", has(self.tex_albedo)),
            // ALBEDO_SRGB / EMISSION_SRGB: native textures are never "SRGBA 8bit ubyte"
            ("ALBEDO_SRGB", false),
        ]);
        if self.v == 2 {
            d.push(("EMISSION_SRGB", false));
        }
        match self.tex_rm {
            None => d.push(("USE_AORM_TEX", has(self.tex_aorm))),
            Some(rm) => d.extend([("USE_RM_TEX", has(rm)), ("USE_AO_TEX", has(self.tex_aorm))]),
        }
        d.push(("VERTEX_COLORS", use_vcol));
        let lightmap = e.texture(self.lightmap).is_some();
        let s = &mut e.cgl.shaders[self.shader];
        for (n, on) in d {
            s.toggle_define(n, on);
        }
        if !use_vcol {
            s.toggle_define("USE_LIGHTMAP", lightmap);
        } else if vcol == "lightmap" {
            s.define("USE_LIGHTMAP", "");
        }
        let s = &mut e.cgl.shaders[self.shader];
        for (n, on) in [
            ("ALPHA_MASKED", alpha == "Masked"),
            ("ALPHA_DITHERED", alpha == "Dithered"),
            ("ALPHA_BLEND", alpha == "Blend"),
            ("TONEMAP_None", tone == "None"),
            ("TONEMAP_sRGB", tone == "sRGB"),
            ("TONEMAP_HejiDawson", tone == "HejiDawson"),
            ("TONEMAP_Photographic", tone == "Photographic"),
        ] {
            s.toggle_define(n, on);
        }
    }

    /// buildShader: one head + body snippet per light of the stack, new light uniforms
    fn build_shader(&self, e: &mut Engine, types: &[&'static str]) {
        let v = self.v;
        let mut head = String::new();
        let mut body = String::new();
        if !types.is_empty() {
            head += pbr_src::LIGHT_INCLUDES[v];
        }
        for (i, ty) in types.iter().enumerate() {
            let n = i.to_string();
            head += &pbr_src::LIGHT_HEAD.replacen("{{LIGHT_INDEX}}", &n, 1);
            let b = match *ty {
                "point" => pbr_src::BODY_POINT[v],
                "directional" => pbr_src::BODY_DIRECTIONAL[v],
                "spot" => pbr_src::BODY_SPOT[v],
                _ => "",
            };
            body += &b.replace("{{LIGHT_INDEX}}", &n);
        }
        let frag = pbr_src::FRAG[v].replace("{{PBR_FRAGMENT_HEAD}}", &head).replace("{{PBR_FRAGMENT_BODY}}", &body);
        let s = &mut e.cgl.shaders[self.shader];
        s.set_source(pbr_src::VERT[v], &frag);
        for i in 0..types.len() {
            let n = |f: &str| format!("lightOP{i}.{f}");
            s.set_or_add_uniform(&n("color"), UniformValue::F3([1.0; 3]));
            s.set_or_add_uniform(&n("position"), UniformValue::F3([0.0, 11.0, 0.0]));
            s.set_or_add_uniform(&n("specular"), UniformValue::F3([1.0; 3]));
            s.set_or_add_uniform(&n("lightProperties"), UniformValue::F4([1.0; 4]));
            s.set_or_add_uniform(&n("conePointAt"), UniformValue::F3([0.0; 3]));
            s.set_or_add_uniform(&n("spotProperties"), UniformValue::F3([0.0; 3]));
            s.set_or_add_uniform(&n("castLight"), UniformValue::I1(1));
        }
    }

    /// updateLights + updateLightUniforms
    fn update_lights(&mut self, e: &mut Engine) {
        let stack = e.cgl.light_stack.clone();
        let types: Vec<&'static str> = stack.iter().map(|l| l.ty).collect();
        if self.built_for.as_ref() != Some(&types) {
            self.build_shader(e, &types);
            self.built_for = Some(types);
        }
        let s = &mut e.cgl.shaders[self.shader];
        for (i, l) in stack.iter().enumerate() {
            let n = |f: &str| format!("lightOP{i}.{f}");
            if let Some(p) = l.position {
                s.set_uniform(&n("position"), UniformValue::F3(p));
            }
            s.set_uniform(&n("color"), UniformValue::F3(l.color));
            s.set_uniform(&n("specular"), UniformValue::F3(l.specular));
            // attenuation is undefined on CGL.Light and unused by the shader
            s.set_uniform(&n("lightProperties"), UniformValue::F4([l.intensity, 0.0, l.falloff, l.radius]));
            s.set_uniform(&n("conePointAt"), UniformValue::F3(l.cone_point_at));
            s.set_uniform(&n("spotProperties"), UniformValue::F3([l.cos_cone_angle, l.cos_cone_angle_inner.unwrap_or(0.0), l.spot_exponent]));
            s.set_uniform(&n("castLight"), UniformValue::I1(l.cast_light.map_or(0, |c| c as i32)));
        }
    }
}

impl Op for PbrMaterial {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        for i in 0..self.bound.len() {
            if self.bound[i].ports.contains(&p) {
                self.sync_bound(e, i);
            }
        }
        let mut defines = vec![
            self.mul_albedo, self.double_sided, self.lightmap_rgbe, self.use_nm_cc, self.use_cc, self.tex_cc_normal, self.tex_albedo,
            self.tex_normal, self.tex_emission, self.tex_height, self.alpha_mode, self.toggle_nmgr, self.tonemapping, self.lightmap,
            self.tex_thin_film, self.optimized_height, self.use_vcol, self.toggle_gr, self.use_thin_film, self.flip, self.vcol_mode,
            self.tex_aorm,
        ];
        defines.extend(self.tex_rm);
        defines.extend(self.gamma);
        defines.extend(self.lightmap_ao);
        if defines.contains(&p) {
            self.update_defines(e);
        }
    }

    fn link_changed(&mut self, e: &mut Engine, p: PortId) {
        // v2/v3: linking or unlinking Occlusion or Roughness/Metallic sets both factors to 1
        if self.tex_rm.is_some() && (p == self.tex_aorm || Some(p) == self.tex_rm) {
            let s = &mut e.cgl.shaders[self.shader];
            s.set_uniform("_Roughness", UniformValue::F1(1.0));
            s.set_uniform("_Metalness", UniformValue::F1(1.0));
        }
    }

    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        e.cgl.shaders[self.shader].pop_textures();
        let num_lights = e.cgl.light_stack.len();
        let use_default_light = e.cgl.pbr_env_stack.is_empty() && !e.is_linked(self.lightmap) && num_lights == 0;
        let env = e.cgl.pbr_env_stack.last().cloned();
        {
            let s = &mut e.cgl.shaders[self.shader];
            if let Some(env) = &env {
                s.set_uniform("envIntensity", UniformValue::F1(env.intensity as f32));
                s.push_texture("IBL_BRDF_LUT", env.lut.clone());
                s.push_texture("_irradiance", env.irradiance.clone());
                s.push_texture("_prefilteredEnvironmentColour", env.prefiltered.clone());
                let lod = if env.mip_levels == 0.0 || env.mip_levels.is_nan() { 7.0 } else { env.mip_levels };
                s.set_uniform("MAX_REFLECTION_LOD", UniformValue::F1(lod as f32));
                s.toggle_define("USE_PARALLAX_CORRECTION", env.parallax);
                if env.parallax {
                    s.set_uniform("_PCOrigin", UniformValue::F3(env.origin));
                    s.set_uniform("_PCboxMin", UniformValue::F3(env.box_min));
                    s.set_uniform("_PCboxMax", UniformValue::F3(env.box_max));
                }
            }
            s.toggle_define("USE_ENVIRONMENT_LIGHTING", env.is_some());
        }
        if use_default_light {
            let inv = glm::invert(&e.cgl.v_matrix).unwrap_or(glm::identity());
            e.cgl.light_stack = vec![crate::cgl::Light {
                ty: "point",
                color: [1.0; 3],
                specular: [1.0; 3],
                position: Some([inv[12], inv[13], inv[14]]),
                intensity: 120.0,
                falloff: 0.5,
                radius: 60.0,
                cos_cone_angle: 0.0,
                cos_cone_angle_inner: None,
                spot_exponent: 0.0,
                cone_point_at: [0.0; 3],
                cast_light: Some(true),
            }];
        }
        if let Some(lut) = e.texture(self.tex_lut) {
            let mips = e.num(self.mip_levels) as f32;
            let irr = e.texture(self.tex_irradiance);
            let pre = e.texture(self.tex_prefiltered);
            let s = &mut e.cgl.shaders[self.shader];
            s.toggle_define("USE_ENVIRONMENT_LIGHTING", true);
            s.push_texture("IBL_BRDF_LUT", lut);
            s.set_uniform("MAX_REFLECTION_LOD", UniformValue::F1(mips));
            if let Some(t) = irr {
                s.push_texture("_irradiance", t);
            }
            if let Some(t) = pre {
                s.push_texture("_prefilteredEnvironmentColour", t);
            }
        }
        let mut texs = vec![("_AlbedoMap", self.tex_albedo)];
        match self.tex_rm {
            None => texs.push(("_AORMMap", self.tex_aorm)),
            Some(rm) => texs.extend([("_AOMap", self.tex_aorm), ("_RMMap", rm)]),
        }
        texs.extend([
            ("_NormalMap", self.tex_normal),
            ("_EmissionMap", self.tex_emission),
            ("_HeightMap", self.tex_height),
            ("_Lightmap", self.lightmap),
            ("_CCNormalMap", self.tex_cc_normal),
            ("_ThinFilmMap", self.tex_thin_film),
        ]);
        for (name, p) in texs {
            if let Some(t) = e.texture(p) {
                e.cgl.shaders[self.shader].push_texture(name, t);
            }
        }
        self.update_lights(e);
        e.cgl.push_shader(self.shader);
        e.trigger(self.next);
        e.cgl.pop_shader();
        if use_default_light {
            e.cgl.light_stack.clear();
        }
    }
}
