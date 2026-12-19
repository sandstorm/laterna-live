//! Native counterpart of cables' CGL: render state, matrix stacks, shaders and meshes.
//! Behaviour follows src/corelibs/cg + cgl in the cables repository.
//!
//! `Cgl` is the context; its methods are spread over the modules by concern: `shader` (shaders and the
//! shader stack), `stacks` (state and matrix stacks), this file (frame start/end, textures, texture effects,
//! drawing).

use laterna_base_gl::{self as gl, Gl, GLuint};
use crate::glm::{self, Mat4};

mod geometry;
mod mesh;
mod shader;
mod stacks;

pub use geometry::*;
pub use mesh::*;
pub use shader::*;
pub use stacks::*;

// ---------------------------------------------------------------------------------------------
// Context

pub struct Cgl {
    pub gl: Gl,
    /// cgl.maxTexSize: GL_MAX_TEXTURE_SIZE of this context
    pub max_tex_size: i32,
    pub width: f32,
    pub height: f32,
    pub p_matrix: Mat4,
    pub v_matrix: Mat4,
    pub m_matrix: Mat4,
    p_stack: Vec<Mat4>,
    v_stack: Vec<Mat4>,
    m_stack: Vec<Mat4>,
    pub shaders: Vec<Shader>,
    shader_stack: Vec<ShaderId>,
    simple_shader: ShaderId,
    pub errors: Vec<String>,
    pub state: GlState,
    pub programs: ProgramCache,
    /// Framebuffer the patch renders into (the screen, or a mixer layer's texture).
    pub target_fbo: GLuint,
    /// Benchmark diagnostic: run the graph and matrix work but issue no draw calls.
    pub skip_draws: bool,
    /// cgl.viewPort and its stack
    pub viewport: [i32; 4],
    viewport_stack: Vec<[i32; 4]>,
    depth_test_stack: Vec<bool>,
    depth_write_stack: Vec<bool>,
    depth_func_stack: Vec<gl::GLenum>,
    /// cgl._stackBlendMode / _stackBlendModePremul
    blend_mode_stack: Vec<(u8, bool)>,
    /// cgl._stackCullFace / _stackCullFaceFacing
    cull_stack: Vec<bool>,
    cull_facing_stack: Vec<gl::GLenum>,
    pub fonts: crate::fonts::FontDb,
    /// the character atlases of the TextMesh ops, by font
    pub(crate) atlases: std::collections::HashMap<String, std::rc::Rc<std::cell::RefCell<crate::ops::gl::meshes::text_mesh::Atlas>>>,
    blend_stack: Vec<bool>,
    fb_stack: Vec<GLuint>,
    /// cgl.currentTextureEffect (set by ImageCompose ops while their children run)
    pub current_effect: Option<std::rc::Rc<std::cell::RefCell<crate::texture::TextureEffect>>>,
    effect_mesh: Option<Mesh>,
    empty_texture: Option<std::rc::Rc<crate::texture::Texture>>,
    /// Texture.getRandomTexture (cgl.randomTexture): created by Engine::random_texture
    pub random_texture: Option<std::rc::Rc<crate::texture::Texture>>,
    /// Texture.getTempTexture (cgl.tempTexture): created by Engine::temp_texture
    pub temp_texture: Option<std::rc::Rc<crate::texture::Texture>>,
    black_texture: Option<std::rc::Rc<crate::texture::Texture>>,
    // --- lights ---
    /// cgl.tempData.lightStack: light ops push while their children run, materials read it
    pub light_stack: Vec<Light>,
    /// cgl.tempData.pbrEnvStack: PbrEnvironmentLight pushes while its children run, PBR materials read the top
    pub pbr_env_stack: Vec<PbrEnv>,
}

/// An entry of cgl.tempData.pbrEnvStack (PbrEnvironmentLight's pbrEnv object)
#[derive(Clone)]
pub struct PbrEnv {
    pub lut: std::rc::Rc<crate::texture::Texture>,
    pub irradiance: std::rc::Rc<crate::texture::Texture>,
    pub prefiltered: std::rc::Rc<crate::texture::Texture>,
    /// texPreFilteredMipLevels
    pub mip_levels: f64,
    pub intensity: f64,
    pub parallax: bool,
    pub origin: [f32; 3],
    pub box_min: [f32; 3],
    pub box_max: [f32; 3],
}

// --- lights ---
/// A light on cgl.tempData.lightStack (CGL.Light, or AmbientLight's own Light object), as the
/// materials read it. `None` stands for a JS `undefined`/`null` field (uniform setValue ignores it).
#[derive(Clone, Debug, PartialEq)]
pub struct Light {
    /// "ambient", "point", "directional" or "spot"
    pub ty: &'static str,
    pub color: [f32; 3],
    pub specular: [f32; 3],
    pub position: Option<[f32; 3]>,
    pub intensity: f32,
    pub falloff: f32,
    pub radius: f32,
    pub cos_cone_angle: f32,
    pub cos_cone_angle_inner: Option<f32>,
    pub spot_exponent: f32,
    pub cone_point_at: [f32; 3],
    /// light.castLight (undefined on ambient lights)
    pub cast_light: Option<bool>,
}

impl Cgl {
    /// cgl.checkTextureSize: a texture side, whole, at least 1, at most `max_tex_size`.
    pub fn check_texture_size(&self, x: f64) -> i32 {
        let x = if x == 0.0 || x.is_nan() { 1.0 } else { x };
        (x.floor().min(self.max_tex_size as f64) as i32).max(1)
    }

    pub fn new(gl: Gl, width: i32, height: i32) -> Cgl {
        let mut max_tex_size = 0;
        unsafe { (gl.GetIntegerv)(gl::MAX_TEXTURE_SIZE, &mut max_tex_size) };
        let mut c = Cgl {
            gl,
            // a context that answers nothing: the size every GLES 3 driver supports at least
            max_tex_size: if max_tex_size > 0 { max_tex_size } else { 2048 },
            width: width as f32,
            height: height as f32,
            p_matrix: glm::identity(),
            v_matrix: glm::identity(),
            m_matrix: glm::identity(),
            p_stack: vec![],
            v_stack: vec![],
            m_stack: vec![],
            shaders: vec![],
            shader_stack: vec![],
            simple_shader: 0,
            errors: vec![],
            state: GlState::default(),
            programs: ProgramCache::new(),
            target_fbo: 0,
            skip_draws: false,
            viewport: [0, 0, width, height],
            viewport_stack: vec![],
            depth_test_stack: vec![],
            depth_write_stack: vec![],
            depth_func_stack: vec![],
            blend_mode_stack: vec![],
            cull_stack: vec![],
            cull_facing_stack: vec![],
            fonts: Default::default(),
            atlases: Default::default(),
            blend_stack: vec![],
            fb_stack: vec![],
            current_effect: None,
            effect_mesh: None,
            empty_texture: None,
            random_texture: None,
            temp_texture: None,
            black_texture: None,
            light_stack: vec![], // --- lights ---
            pbr_env_stack: vec![],
        };
        let default_frag = "\nIN vec2 texCoord;\n{{MODULES_HEAD}}\nvoid main()\n{\n    vec4 col=vec4(0.5,0.5,0.5,1.0);\n    {{MODULE_COLOR}}\n    outColor = col;\n}";
        c.simple_shader = c.add_shader(Shader::new("simpleshader", shader!("default.vert"), default_frag));
        c
    }

    /// cgl.renderStart (MainLoop): default GL state, viewport, matrix stacks, simple shader.
    pub fn render_start(&mut self) {
        let gl = &self.gl;
        // Another patch (mixer layer) may have used the context in between.
        self.state.program = 0;
        self.state.vao = 0;
        self.state.p_state += 1;
        self.state.v_state += 1;
        unsafe {
            (gl.BindFramebuffer)(gl::FRAMEBUFFER, self.target_fbo);
            (gl.Enable)(gl::DEPTH_TEST);
            (gl.DepthMask)(1);
            (gl.DepthFunc)(gl::LEQUAL);
            (gl.CullFace)(gl::BACK);
            (gl.Disable)(gl::CULL_FACE);
            (gl.Viewport)(0, 0, self.width as i32, self.height as i32);
            // BLEND_NORMAL, not premultiplied
            (gl.Enable)(gl::BLEND);
            (gl.BlendEquationSeparate)(gl::FUNC_ADD, gl::FUNC_ADD);
            (gl.BlendFuncSeparate)(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA, gl::ONE, gl::ONE_MINUS_SRC_ALPHA);
        }
        // cables passes 45 straight to mat4.perspective, which takes radians.
        self.p_matrix = glm::perspective(45.0, self.width as f64 / self.height as f64, 0.1, 1000.0);
        self.m_matrix = glm::translate(&glm::identity(), [0.0, 0.0, 0.0]);
        self.v_matrix = glm::translate(&glm::identity(), [0.0, 0.0, -2.0]);
        self.p_stack.clear();
        self.m_stack.clear();
        self.v_stack.clear();
        self.shader_stack.clear();
        self.shader_stack.push(self.simple_shader);
        self.viewport = [0, 0, self.width as i32, self.height as i32];
        self.viewport_stack.clear();
        self.depth_test_stack = vec![true];
        self.depth_write_stack = vec![true];
        self.depth_func_stack = vec![gl::LEQUAL];
        self.blend_stack = vec![true];
        self.blend_mode_stack = vec![(BLEND_NORMAL, false)];
        self.cull_stack = vec![false];
        self.cull_facing_stack = vec![gl::BACK];
        self.fb_stack = vec![self.target_fbo];
        self.current_effect = None;
    }

    /// cgl.setTexture(slot, tex)
    pub fn set_texture(&self, slot: u32, tex: GLuint) {
        unsafe {
            (self.gl.ActiveTexture)(gl::TEXTURE0 + slot);
            (self.gl.BindTexture)(gl::TEXTURE_2D, tex);
        }
    }

    /// end of cgl.renderStart (after the next-frame callbacks): unbind all texture slots
    pub fn reset_texture_units(&self) {
        unsafe {
            for i in 0..16 {
                (self.gl.ActiveTexture)(gl::TEXTURE0 + i);
                (self.gl.BindTexture)(gl::TEXTURE_2D, 0);
            }
            (self.gl.ActiveTexture)(gl::TEXTURE0);
        }
    }

    /// CGL.Texture.getBlackTexture: 8x8 opaque black, nearest, repeat
    pub fn black_texture(&mut self) -> std::rc::Rc<crate::texture::Texture> {
        if self.black_texture.is_none() {
            use crate::texture::*;
            let px: Vec<u8> = (0..8 * 8).flat_map(|_| [0, 0, 0, 255]).collect();
            self.black_texture = Some(Texture::new(&self.gl, 8, 8, Filter::Nearest, Wrap::Repeat, PixelFormat::Rgba8, Some(&px)));
        }
        self.black_texture.clone().unwrap()
    }

    /// CGL.Texture.getEmptyTexture: 8x8 transparent black, nearest, repeat
    pub fn empty_texture(&mut self) -> std::rc::Rc<crate::texture::Texture> {
        if self.empty_texture.is_none() {
            use crate::texture::*;
            self.empty_texture = Some(Texture::new(&self.gl, 8, 8, Filter::Nearest, Wrap::Repeat, PixelFormat::Rgba8, Some(&[0u8; 8 * 8 * 4])));
        }
        self.empty_texture.clone().unwrap()
    }

    // -- texture effects ------------------------------------------------------------------------

    /// TextureEffect.continueEffect (called by startEffect)
    pub fn effect_begin(&mut self, target_w: i32, target_h: i32) {
        self.push_depth_test(false);
        self.push_model_matrix();
        self.push_p_matrix();
        self.push_viewport(0, 0, target_w, target_h);
        self.set_projection(glm::perspective(45.0, target_w as f64 / target_h as f64, 0.1, 1100.0));
        self.push_p_matrix();
        self.set_projection(glm::identity());
        self.push_view_matrix();
        self.set_view(glm::identity());
        self.push_model_matrix();
        self.m_matrix = glm::identity();
    }

    /// TextureEffect.endEffect
    pub fn effect_end(&mut self) {
        self.pop_depth_test();
        self.pop_model_matrix();
        self.pop_p_matrix();
        self.pop_model_matrix();
        self.pop_view_matrix();
        self.pop_p_matrix();
        self.pop_viewport();
    }

    /// currentTextureEffect.bind(): render into the effect's current target
    pub fn effect_bind(&mut self) {
        let fb = self.current_effect.as_ref().map(|e| e.borrow().bind_target_fb());
        if let Some(fb) = fb {
            self.push_framebuffer(fb);
        }
    }

    /// currentTextureEffect.finish(): full-screen pass with the current shader, then swap
    pub fn effect_finish(&mut self) {
        if self.effect_mesh.is_none() {
            // MESHES.getSimpleRect
            let g = Geometry {
                vertices: vec![1.0, 1.0, 0.0, -1.0, 1.0, 0.0, 1.0, -1.0, 0.0, -1.0, -1.0, 0.0],
                tex_coords: vec![1.0, 1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0],
                normals: vec![0.0; 12],
                indices: vec![0, 1, 2, 2, 1, 3],
                ..Default::default()
            };
            self.effect_mesh = Some(Mesh::new(&self.gl, &g));
            self.state.vao = 0;
        }
        let mesh = self.effect_mesh.take().unwrap();
        self.draw(&mesh);
        self.effect_mesh = Some(mesh);
        self.pop_framebuffer();
        if let Some(e) = &self.current_effect {
            e.borrow_mut().after_pass();
        }
    }

    pub fn render_end(&mut self) {
        self.shader_stack.clear();
    }

    pub fn clear(&self, r: f32, g: f32, b: f32, a: f32, depth: bool) {
        unsafe {
            (self.gl.ClearColor)(r, g, b, a);
            (self.gl.Clear)(gl::COLOR_BUFFER_BIT | if depth { gl::DEPTH_BUFFER_BIT } else { 0 });
        }
    }

    /// mesh.render(cgl.getShader())
    pub fn draw(&mut self, mesh: &Mesh) {
        if self.skip_draws {
            return;
        }
        let id = self.current_shader();
        let (p, v, m) = (self.p_matrix, self.v_matrix, self.m_matrix);
        let shader = &mut self.shaders[id];
        let ok = shader.bind(id, &self.gl, &mut self.state, &mut self.programs, &p, &v, &m);
        if let Some(e) = shader.compile_error.take() {
            self.errors.push(e);
        }
        if !ok {
            return;
        }
        let prim = shader.prim.or(mesh.prim).unwrap_or(gl::TRIANGLES);
        // shader.wireframe: draw the unindexed copy with barycentric coordinates
        let wire;
        let mesh = if shader.wireframe && mesh.instances == 0 {
            if mesh.wire.borrow().is_none() {
                self.state.vao = 0; // building it binds VAOs
            }
            wire = mesh.wireframe(&self.gl);
            wire.as_deref().unwrap_or(mesh)
        } else {
            mesh
        };
        unsafe {
            if self.state.vao != mesh.vao {
                (self.gl.BindVertexArray)(mesh.vao);
                self.state.vao = mesh.vao;
            }
            if mesh.instances > 0 && mesh.indexed {
                (self.gl.DrawElementsInstanced)(prim, mesh.count, gl::UNSIGNED_INT, std::ptr::null(), mesh.instances);
            } else if mesh.instances > 0 {
                (self.gl.DrawArraysInstanced)(prim, 0, mesh.count, mesh.instances);
            } else if mesh.indexed {
                (self.gl.DrawElements)(prim, mesh.count, gl::UNSIGNED_INT, std::ptr::null());
            } else {
                (self.gl.DrawArrays)(prim, 0, mesh.count);
            }
        }
    }
}

impl Drop for Cgl {
    /// The programs are shared with the other contexts of the group: they would outlive this one.
    fn drop(&mut self) {
        for (_, p) in self.programs.drain() {
            unsafe { (self.gl.DeleteProgram)(p) };
        }
    }
}
