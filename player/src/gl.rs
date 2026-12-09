//! OpenGL ES 3 through EGL, loaded at runtime with dlopen (no build-time GL dependency).
//!
//! Linux: Mesa's libEGL/libGLESv2. macOS: ANGLE's libEGL.dylib / libGLESv2.dylib (Metal backend),
//! bundled next to the binary (see open_lib); CABLES_EGL / CABLES_GLES override. The headless path renders into an
//! offscreen framebuffer; a windowed fullscreen path would only swap the surface.
#![allow(non_snake_case, clippy::too_many_arguments)]

use std::ffi::{c_char, c_int, c_uint, c_void, CString};

pub type GLenum = c_uint;
pub type GLuint = c_uint;
pub type GLint = c_int;
pub type GLsizei = c_int;
pub type GLfloat = f32;
pub type GLboolean = u8;

pub const COLOR_BUFFER_BIT: GLenum = 0x4000;
pub const DEPTH_BUFFER_BIT: GLenum = 0x0100;
pub const TRIANGLES: GLenum = 0x0004;
pub const LINE_STRIP: GLenum = 0x0003;
pub const DEPTH_TEST: GLenum = 0x0B71;
pub const CULL_FACE: GLenum = 0x0B44;
pub const BLEND: GLenum = 0x0BE2;
pub const BACK: GLenum = 0x0405;
pub const LEQUAL: GLenum = 0x0203;
pub const FUNC_ADD: GLenum = 0x8006;
pub const ONE: GLenum = 1;
pub const SRC_ALPHA: GLenum = 0x0302;
pub const ONE_MINUS_SRC_ALPHA: GLenum = 0x0303;
pub const ARRAY_BUFFER: GLenum = 0x8892;
pub const ELEMENT_ARRAY_BUFFER: GLenum = 0x8893;
pub const STATIC_DRAW: GLenum = 0x88E4;
pub const FLOAT: GLenum = 0x1406;
pub const UNSIGNED_INT: GLenum = 0x1405;
pub const UNSIGNED_BYTE: GLenum = 0x1401;
pub const VERTEX_SHADER: GLenum = 0x8B31;
pub const FRAGMENT_SHADER: GLenum = 0x8B30;
pub const COMPILE_STATUS: GLenum = 0x8B81;
pub const LINK_STATUS: GLenum = 0x8B82;
pub const INFO_LOG_LENGTH: GLenum = 0x8B84;
pub const FRAMEBUFFER: GLenum = 0x8D40;
pub const RENDERBUFFER: GLenum = 0x8D41;
pub const RGBA8: GLenum = 0x8058;
pub const RGBA: GLenum = 0x1908;
pub const DEPTH24_STENCIL8: GLenum = 0x88F0;
pub const COLOR_ATTACHMENT0: GLenum = 0x8CE0;
pub const DEPTH_STENCIL_ATTACHMENT: GLenum = 0x821A;
pub const FRAMEBUFFER_COMPLETE: GLenum = 0x8CD5;
pub const PACK_ALIGNMENT: GLenum = 0x0D05;
pub const VERSION: GLenum = 0x1F02;
pub const TEXTURE_2D: GLenum = 0x0DE1;
pub const TEXTURE0: GLenum = 0x84C0;
pub const TEXTURE_MIN_FILTER: GLenum = 0x2801;
pub const TEXTURE_MAG_FILTER: GLenum = 0x2800;
pub const TEXTURE_WRAP_S: GLenum = 0x2802;
pub const TEXTURE_WRAP_T: GLenum = 0x2803;
pub const NEAREST: GLint = 0x2600;
pub const LINEAR: GLint = 0x2601;
pub const LINEAR_MIPMAP_LINEAR: GLint = 0x2703;
pub const REPEAT: GLint = 0x2901;
pub const MIRRORED_REPEAT: GLint = 0x8370;
pub const RGBA16F: GLenum = 0x881A;
pub const RGBA32F: GLenum = 0x8814;
pub const HALF_FLOAT: GLenum = 0x140B;
pub const UNPACK_ALIGNMENT: GLenum = 0x0CF5;
pub const CLAMP_TO_EDGE: GLint = 0x812F;
pub const RENDERER: GLenum = 0x1F01;
pub const READ_FRAMEBUFFER: GLenum = 0x8CA8;
pub const DRAW_FRAMEBUFFER: GLenum = 0x8CA9;
pub const DEPTH_ATTACHMENT: GLenum = 0x8D00;
pub const DEPTH_COMPONENT: GLenum = 0x1902;
pub const DEPTH_COMPONENT32F: GLenum = 0x8CAC;
pub const MAX_SAMPLES: GLenum = 0x8D57;

extern "C" {
    fn dlopen(file: *const c_char, flag: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, sym: *const c_char) -> *mut c_void;
}

fn cstr(s: &str) -> CString {
    CString::new(s).unwrap()
}

/// Search order: `$env`, then next to the executable (bundled ANGLE on macOS: same folder,
/// the parent for `cargo test` binaries in target/*/deps, ../Frameworks in an app bundle),
/// then the system library path.
unsafe fn open_lib(env: &str, candidates: &[&str]) -> Result<*mut c_void, String> {
    let mut names: Vec<String> = std::env::var(env).ok().filter(|s| !s.is_empty()).into_iter().collect();
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.to_path_buf())) {
        for sub in [".", "..", "../Frameworks"] {
            for c in candidates {
                let p = dir.join(sub).join(c);
                if p.exists() {
                    names.push(p.to_string_lossy().into_owned());
                }
            }
        }
    }
    names.extend(candidates.iter().map(|s| s.to_string()));
    for n in &names {
        let h = dlopen(cstr(n).as_ptr(), 2 /* RTLD_NOW */);
        if !h.is_null() {
            return Ok(h);
        }
    }
    Err(format!("could not load any of {:?} (set {})", names, env))
}

macro_rules! gl_api {
    ($( fn $name:ident ( $($arg:ident : $ty:ty),* ) $(-> $ret:ty)? ; )*) => {
        /// GL ES 3 entry points, resolved at startup.
        #[derive(Clone, Copy)]
        pub struct Gl { $( pub $name: unsafe extern "C" fn($($ty),*) $(-> $ret)?, )* }
        impl Gl {
            unsafe fn load(get: &dyn Fn(&str) -> *mut c_void) -> Result<Gl, String> {
                Ok(Gl { $( $name: {
                    let p = get(concat!("gl", stringify!($name)));
                    if p.is_null() { return Err(concat!("missing GL function gl", stringify!($name)).into()); }
                    std::mem::transmute::<*mut c_void, unsafe extern "C" fn($($ty),*) $(-> $ret)?>(p)
                }, )* })
            }
        }
    };
}

gl_api! {
    fn GetString(name: GLenum) -> *const u8;
    fn GetError() -> GLenum;
    fn Viewport(x: GLint, y: GLint, w: GLsizei, h: GLsizei);
    fn ClearColor(r: GLfloat, g: GLfloat, b: GLfloat, a: GLfloat);
    fn Clear(mask: GLenum);
    fn ColorMask(r: GLboolean, g: GLboolean, b: GLboolean, a: GLboolean);
    fn Enable(cap: GLenum);
    fn Disable(cap: GLenum);
    fn BlendFuncSeparate(a: GLenum, b: GLenum, c: GLenum, d: GLenum);
    fn BlendEquationSeparate(a: GLenum, b: GLenum);
    fn DepthFunc(f: GLenum);
    fn DepthMask(f: GLboolean);
    fn CullFace(f: GLenum);
    fn CreateShader(kind: GLenum) -> GLuint;
    fn ShaderSource(s: GLuint, n: GLsizei, src: *const *const c_char, len: *const GLint);
    fn CompileShader(s: GLuint);
    fn GetShaderiv(s: GLuint, p: GLenum, out: *mut GLint);
    fn GetShaderInfoLog(s: GLuint, max: GLsizei, len: *mut GLsizei, log: *mut c_char);
    fn DeleteShader(s: GLuint);
    fn CreateProgram() -> GLuint;
    fn AttachShader(p: GLuint, s: GLuint);
    fn BindAttribLocation(p: GLuint, i: GLuint, name: *const c_char);
    fn LinkProgram(p: GLuint);
    fn GetProgramiv(p: GLuint, q: GLenum, out: *mut GLint);
    fn GetProgramInfoLog(p: GLuint, max: GLsizei, len: *mut GLsizei, log: *mut c_char);
    fn UseProgram(p: GLuint);
    fn GetUniformLocation(p: GLuint, name: *const c_char) -> GLint;
    fn GetAttribLocation(p: GLuint, name: *const c_char) -> GLint;
    fn Uniform1f(l: GLint, a: GLfloat);
    fn Uniform1i(l: GLint, a: GLint);
    fn Uniform2f(l: GLint, a: GLfloat, b: GLfloat);
    fn Uniform3f(l: GLint, a: GLfloat, b: GLfloat, c: GLfloat);
    fn Uniform4f(l: GLint, a: GLfloat, b: GLfloat, c: GLfloat, d: GLfloat);
    fn UniformMatrix4fv(l: GLint, n: GLsizei, t: GLboolean, v: *const GLfloat);
    fn GenBuffers(n: GLsizei, out: *mut GLuint);
    fn DeleteBuffers(n: GLsizei, b: *const GLuint);
    fn BindBuffer(t: GLenum, b: GLuint);
    fn BufferData(t: GLenum, size: isize, data: *const c_void, usage: GLenum);
    fn GenVertexArrays(n: GLsizei, out: *mut GLuint);
    fn DeleteVertexArrays(n: GLsizei, v: *const GLuint);
    fn BindVertexArray(v: GLuint);
    fn EnableVertexAttribArray(i: GLuint);
    fn DisableVertexAttribArray(i: GLuint);
    fn VertexAttribPointer(i: GLuint, size: GLint, t: GLenum, norm: GLboolean, stride: GLsizei, off: *const c_void);
    fn VertexAttrib1f(i: GLuint, x: GLfloat);
    fn DrawElements(mode: GLenum, count: GLsizei, t: GLenum, off: *const c_void);
    fn DrawArrays(mode: GLenum, first: GLint, count: GLsizei);
    fn GenFramebuffers(n: GLsizei, out: *mut GLuint);
    fn BindFramebuffer(t: GLenum, f: GLuint);
    fn GenRenderbuffers(n: GLsizei, out: *mut GLuint);
    fn BindRenderbuffer(t: GLenum, r: GLuint);
    fn RenderbufferStorage(t: GLenum, fmt: GLenum, w: GLsizei, h: GLsizei);
    fn FramebufferRenderbuffer(t: GLenum, att: GLenum, rt: GLenum, r: GLuint);
    fn CheckFramebufferStatus(t: GLenum) -> GLenum;
    fn ReadPixels(x: GLint, y: GLint, w: GLsizei, h: GLsizei, fmt: GLenum, t: GLenum, out: *mut c_void);
    fn PixelStorei(p: GLenum, v: GLint);
    fn Finish();
    fn GenTextures(n: GLsizei, out: *mut GLuint);
    fn BindTexture(t: GLenum, tex: GLuint);
    fn TexImage2D(t: GLenum, level: GLint, ifmt: GLint, w: GLsizei, h: GLsizei, border: GLint, fmt: GLenum, ty: GLenum, data: *const c_void);
    fn TexSubImage2D(t: GLenum, level: GLint, x: GLint, y: GLint, w: GLsizei, h: GLsizei, fmt: GLenum, ty: GLenum, data: *const c_void);
    fn TexParameteri(t: GLenum, p: GLenum, v: GLint);
    fn ActiveTexture(unit: GLenum);
    fn FramebufferTexture2D(t: GLenum, att: GLenum, tt: GLenum, tex: GLuint, level: GLint);
    fn GenerateMipmap(t: GLenum);
    fn DeleteTextures(n: GLsizei, t: *const GLuint);
    fn DeleteFramebuffers(n: GLsizei, f: *const GLuint);
    fn Uniform2i(l: GLint, a: GLint, b: GLint);
    fn VertexAttribDivisor(i: GLuint, d: GLuint);
    fn DrawElementsInstanced(mode: GLenum, count: GLsizei, t: GLenum, off: *const c_void, n: GLsizei);
    fn BlitFramebuffer(sx0: GLint, sy0: GLint, sx1: GLint, sy1: GLint, dx0: GLint, dy0: GLint, dx1: GLint, dy1: GLint, mask: GLenum, filter: GLenum);
    fn RenderbufferStorageMultisample(t: GLenum, samples: GLsizei, fmt: GLenum, w: GLsizei, h: GLsizei);
    fn DeleteRenderbuffers(n: GLsizei, r: *const GLuint);
    fn GetIntegerv(p: GLenum, out: *mut GLint);
}

impl Gl {
    pub fn string(&self, name: GLenum) -> String {
        unsafe {
            let p = (self.GetString)(name);
            if p.is_null() {
                return String::new();
            }
            std::ffi::CStr::from_ptr(p as *const c_char).to_string_lossy().into_owned()
        }
    }
}

/// A GL ES 3 context with an offscreen RGBA8 + depth framebuffer of a fixed size.
pub struct Headless {
    pub gl: Gl,
    pub width: i32,
    pub height: i32,
    pub fbo: GLuint,
}

type EglGetProc = unsafe extern "C" fn(*const c_char) -> *mut c_void;

impl Headless {
    pub fn new(width: i32, height: i32) -> Result<Headless, String> {
        unsafe {
            let egl = open_lib("CABLES_EGL", &["libEGL.so.1", "libEGL.so", "libEGL.dylib"])?;
            let gles = open_lib("CABLES_GLES", &["libGLESv2.so.2", "libGLESv2.so", "libGLESv2.dylib"])?;
            let sym = |h: *mut c_void, n: &str| dlsym(h, cstr(n).as_ptr());
            let get_proc: EglGetProc = std::mem::transmute(sym(egl, "eglGetProcAddress"));
            let egl_fn = |n: &str| {
                let p = sym(egl, n);
                if p.is_null() { get_proc(cstr(n).as_ptr()) } else { p }
            };

            type GetPlatformDisplay = unsafe extern "C" fn(c_uint, *mut c_void, *const isize) -> *mut c_void;
            type GetDisplay = unsafe extern "C" fn(*mut c_void) -> *mut c_void;
            type Initialize = unsafe extern "C" fn(*mut c_void, *mut c_int, *mut c_int) -> c_uint;
            type BindApi = unsafe extern "C" fn(c_uint) -> c_uint;
            type ChooseConfig = unsafe extern "C" fn(*mut c_void, *const c_int, *mut *mut c_void, c_int, *mut c_int) -> c_uint;
            type CreateContext = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *const c_int) -> *mut c_void;
            type MakeCurrent = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void) -> c_uint;
            type GetError = unsafe extern "C" fn() -> c_int;

            const EGL_PLATFORM_SURFACELESS_MESA: c_uint = 0x31DD;
            const EGL_OPENGL_ES_API: c_uint = 0x30A0;
            const EGL_NONE: c_int = 0x3038;
            let egl_error: GetError = std::mem::transmute(egl_fn("eglGetError"));

            // Prefer a surfaceless display (no window system needed); fall back to the default display.
            let mut dpy = std::ptr::null_mut();
            let gpd = egl_fn("eglGetPlatformDisplayEXT");
            if !gpd.is_null() {
                dpy = std::mem::transmute::<_, GetPlatformDisplay>(gpd)(EGL_PLATFORM_SURFACELESS_MESA, std::ptr::null_mut(), std::ptr::null());
            }
            if dpy.is_null() {
                dpy = std::mem::transmute::<_, GetDisplay>(egl_fn("eglGetDisplay"))(std::ptr::null_mut());
            }
            let (mut major, mut minor) = (0, 0);
            if std::mem::transmute::<_, Initialize>(egl_fn("eglInitialize"))(dpy, &mut major, &mut minor) == 0 {
                return Err(format!("eglInitialize failed (0x{:x})", egl_error()));
            }
            std::mem::transmute::<_, BindApi>(egl_fn("eglBindAPI"))(EGL_OPENGL_ES_API);
            // EGL_RENDERABLE_TYPE = EGL_OPENGL_ES3_BIT, EGL_SURFACE_TYPE = 0 (no surface needed)
            let attrs = [0x3040, 0x40, 0x3033, 0, EGL_NONE];
            let mut config = std::ptr::null_mut();
            let mut n = 0;
            if std::mem::transmute::<_, ChooseConfig>(egl_fn("eglChooseConfig"))(dpy, attrs.as_ptr(), &mut config, 1, &mut n) == 0 || n == 0 {
                return Err(format!("eglChooseConfig found no GLES3 config (0x{:x})", egl_error()));
            }
            let ctx_attrs = [0x3098 /* EGL_CONTEXT_MAJOR_VERSION */, 3, EGL_NONE];
            let ctx = std::mem::transmute::<_, CreateContext>(egl_fn("eglCreateContext"))(dpy, config, std::ptr::null_mut(), ctx_attrs.as_ptr());
            if ctx.is_null() {
                return Err(format!("eglCreateContext failed (0x{:x})", egl_error()));
            }
            if std::mem::transmute::<_, MakeCurrent>(egl_fn("eglMakeCurrent"))(dpy, std::ptr::null_mut(), std::ptr::null_mut(), ctx) == 0 {
                return Err(format!("eglMakeCurrent failed (0x{:x})", egl_error()));
            }

            let gl = Gl::load(&|name| {
                let p = sym(gles, name);
                if p.is_null() { get_proc(cstr(name).as_ptr()) } else { p }
            })?;

            let (mut fbo, mut color, mut depth) = (0, 0, 0);
            (gl.GenFramebuffers)(1, &mut fbo);
            (gl.BindFramebuffer)(FRAMEBUFFER, fbo);
            (gl.GenRenderbuffers)(1, &mut color);
            (gl.BindRenderbuffer)(RENDERBUFFER, color);
            (gl.RenderbufferStorage)(RENDERBUFFER, RGBA8, width, height);
            (gl.FramebufferRenderbuffer)(FRAMEBUFFER, COLOR_ATTACHMENT0, RENDERBUFFER, color);
            (gl.GenRenderbuffers)(1, &mut depth);
            (gl.BindRenderbuffer)(RENDERBUFFER, depth);
            (gl.RenderbufferStorage)(RENDERBUFFER, DEPTH24_STENCIL8, width, height);
            (gl.FramebufferRenderbuffer)(FRAMEBUFFER, DEPTH_STENCIL_ATTACHMENT, RENDERBUFFER, depth);
            if (gl.CheckFramebufferStatus)(FRAMEBUFFER) != FRAMEBUFFER_COMPLETE {
                return Err("offscreen framebuffer incomplete".into());
            }
            Ok(Headless { gl, width, height, fbo })
        }
    }

    pub fn bind_default(&self) {
        unsafe { (self.gl.BindFramebuffer)(FRAMEBUFFER, self.fbo) }
    }

    /// Reads the frame as RGBA, top row first (like a canvas).
    pub fn read_rgba(&self) -> Vec<u8> {
        let (w, h) = (self.width as usize, self.height as usize);
        let mut px = vec![0u8; w * h * 4];
        unsafe {
            (self.gl.BindFramebuffer)(FRAMEBUFFER, self.fbo);
            (self.gl.PixelStorei)(PACK_ALIGNMENT, 1);
            (self.gl.ReadPixels)(0, 0, self.width, self.height, RGBA, UNSIGNED_BYTE, px.as_mut_ptr() as *mut c_void);
        }
        let mut flipped = vec![0u8; px.len()];
        for y in 0..h {
            flipped[y * w * 4..(y + 1) * w * 4].copy_from_slice(&px[(h - 1 - y) * w * 4..(h - y) * w * 4]);
        }
        flipped
    }
}
