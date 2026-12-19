use std::rc::Rc;
use crate::cgl::{Geometry, Mesh, PbrEnv, Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::gl::framebuffer::Framebuffer2;
use crate::ops::gl::textures::text_texture::simple_rect;
use crate::texture::{Filter, PixelFormat, Texture, Wrap};
use laterna_base_gl as gl;
use super::cubemap_framebuffer::CubemapFb;

const IRRADIANCE_VERT: &str = shader!("ops/Ops.Gl.Pbr.PbrEnvironmentLight/att_irradiance.vert");

const IRRADIANCE_FRAG: &str = shader!("ops/Ops.Gl.Pbr.PbrEnvironmentLight/att_irradiance.frag");

const PREFILTERING_VERT: &str = shader!("ops/Ops.Gl.Pbr.PbrEnvironmentLight/att_prefiltering.vert");

const PREFILTERING_FRAG: &str = shader!("ops/Ops.Gl.Pbr.PbrEnvironmentLight/att_prefiltering.frag");

const IBLLUT_VERT: &str = shader!("ops/Ops.Gl.Pbr.PbrEnvironmentLight/att_IBLLUT.vert");

const IBLLUT_FRAG: &str = shader!("ops/Ops.Gl.Pbr.PbrEnvironmentLight/att_IBLLUT.frag");

/// Math.log(size) * 1.44269504088896340736 as JavaScript computes it (64 -> 5.999.., so 1 + floor = 6)
fn mip_levels(size: f64) -> f64 {
    1.0 + (size.ln() * 1.442_695_040_888_963_4).floor()
}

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
            self.rect = Some(simple_rect(e));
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
