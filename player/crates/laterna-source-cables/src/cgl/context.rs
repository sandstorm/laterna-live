//! `Cgl`: the GL context of a patch with its state, stacks, shaders and fonts.

use laterna_base_gl::{self as gl, Gl, GLuint};
use crate::cgl::{GlState, Mesh, ProgramCache, Shader, ShaderId};
use crate::glm::{self, Mat4};
use super::lights::{Light, PbrEnv};

pub struct Cgl {
    pub gl: Gl,
    /// cgl.maxTexSize: GL_MAX_TEXTURE_SIZE of this context
    pub max_tex_size: i32,
    pub width: f32,
    pub height: f32,
    pub p_matrix: Mat4,
    pub v_matrix: Mat4,
    pub m_matrix: Mat4,
    pub(super) p_stack: Vec<Mat4>,
    pub(super) v_stack: Vec<Mat4>,
    pub(super) m_stack: Vec<Mat4>,
    pub shaders: Vec<Shader>,
    pub(super) shader_stack: Vec<ShaderId>,
    pub(super) simple_shader: ShaderId,
    pub errors: Vec<String>,
    pub state: GlState,
    pub programs: ProgramCache,
    /// Framebuffer the patch renders into (the screen, or a mixer layer's texture).
    pub target_fbo: GLuint,
    /// Benchmark diagnostic: run the graph and matrix work but issue no draw calls.
    pub skip_draws: bool,
    /// cgl.viewPort and its stack
    pub viewport: [i32; 4],
    pub(super) viewport_stack: Vec<[i32; 4]>,
    pub(super) depth_test_stack: Vec<bool>,
    pub(super) depth_write_stack: Vec<bool>,
    pub(super) depth_func_stack: Vec<gl::GLenum>,
    /// cgl._stackBlendMode / _stackBlendModePremul
    pub(super) blend_mode_stack: Vec<(u8, bool)>,
    /// cgl._stackCullFace / _stackCullFaceFacing
    pub(super) cull_stack: Vec<bool>,
    pub(super) cull_facing_stack: Vec<gl::GLenum>,
    pub fonts: crate::fonts::FontDb,
    /// the character atlases of the TextMesh ops, by font
    pub(crate) atlases: std::collections::HashMap<String, std::rc::Rc<std::cell::RefCell<crate::ops::gl::meshes::text_mesh::Atlas>>>,
    pub(super) blend_stack: Vec<bool>,
    pub(super) fb_stack: Vec<GLuint>,
    /// cgl.currentTextureEffect (set by ImageCompose ops while their children run)
    pub current_effect: Option<std::rc::Rc<std::cell::RefCell<crate::texture::TextureEffect>>>,
    pub(super) effect_mesh: Option<Mesh>,
    pub(super) empty_texture: std::cell::OnceCell<std::rc::Rc<crate::texture::Texture>>,
    /// Texture.getRandomTexture (cgl.randomTexture): created by Engine::random_texture
    pub random_texture: Option<std::rc::Rc<crate::texture::Texture>>,
    /// Texture.getTempTexture (cgl.tempTexture): created by Engine::temp_texture
    pub temp_texture: Option<std::rc::Rc<crate::texture::Texture>>,
    pub(super) black_texture: std::cell::OnceCell<std::rc::Rc<crate::texture::Texture>>,
    // --- lights ---
    /// cgl.tempData.lightStack: light ops push while their children run, materials read it
    pub light_stack: Vec<Light>,
    /// cgl.tempData.pbrEnvStack: PbrEnvironmentLight pushes while its children run, PBR materials read the top
    pub pbr_env_stack: Vec<PbrEnv>,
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
            empty_texture: Default::default(),
            random_texture: None,
            temp_texture: None,
            black_texture: Default::default(),
            light_stack: vec![], // --- lights ---
            pbr_env_stack: vec![],
        };
        let default_frag = "\nIN vec2 texCoord;\n{{MODULES_HEAD}}\nvoid main()\n{\n    vec4 col=vec4(0.5,0.5,0.5,1.0);\n    {{MODULE_COLOR}}\n    outColor = col;\n}";
        c.simple_shader = c.add_shader(Shader::new("simpleshader", shader!("default.vert"), default_frag));
        c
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
