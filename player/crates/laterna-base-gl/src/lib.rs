//! OpenGL ES 3 through EGL, loaded at runtime with dlopen (no build-time GL dependency).
//!
//! Linux: Mesa's libEGL/libGLESv2. macOS: ANGLE's libEGL.dylib / libGLESv2.dylib (Metal backend),
//! bundled next to the binary (see open_lib); LATERNA_EGL / LATERNA_GLES override. The headless path renders into an
//! offscreen framebuffer; a windowed fullscreen path would only swap the surface.
#![allow(non_snake_case, clippy::too_many_arguments)]

use std::ffi::{c_char, c_int, c_uint, c_void, CString};

pub mod external;
pub mod pack;
mod render_target;
pub use render_target::RenderTarget;

pub type GLenum = c_uint;
pub type GLuint = c_uint;
pub type GLint = c_int;
pub type GLsizei = c_int;
pub type GLfloat = f32;
pub type GLboolean = u8;

pub const COLOR_BUFFER_BIT: GLenum = 0x4000;
pub const DEPTH_BUFFER_BIT: GLenum = 0x0100;
pub const TRIANGLES: GLenum = 0x0004;
pub const POINTS: GLenum = 0x0000;
pub const LINE_STRIP: GLenum = 0x0003;
pub const DEPTH_TEST: GLenum = 0x0B71;
pub const CULL_FACE: GLenum = 0x0B44;
pub const BLEND: GLenum = 0x0BE2;
pub const SCISSOR_TEST: GLenum = 0x0C11;
pub const BACK: GLenum = 0x0405;
pub const FRONT: GLenum = 0x0404;
pub const FRONT_AND_BACK: GLenum = 0x0408;
pub const ZERO: GLenum = 0;
pub const SRC_COLOR: GLenum = 0x0300;
pub const ONE_MINUS_SRC_COLOR: GLenum = 0x0301;
pub const DST_ALPHA: GLenum = 0x0304;
pub const ONE_MINUS_DST_ALPHA: GLenum = 0x0305;
pub const DST_COLOR: GLenum = 0x0306;
pub const ONE_MINUS_DST_COLOR: GLenum = 0x0307;
pub const SRC_ALPHA_SATURATE: GLenum = 0x0308;
pub const CONSTANT_COLOR: GLenum = 0x8001;
pub const ONE_MINUS_CONSTANT_COLOR: GLenum = 0x8002;
pub const CONSTANT_ALPHA: GLenum = 0x8003;
pub const ONE_MINUS_CONSTANT_ALPHA: GLenum = 0x8004;
pub const FUNC_SUBTRACT: GLenum = 0x800A;
pub const FUNC_REVERSE_SUBTRACT: GLenum = 0x800B;
pub const MIN: GLenum = 0x8007;
pub const MAX: GLenum = 0x8008;
pub const NEVER: GLenum = 0x0200;
pub const LESS: GLenum = 0x0201;
pub const EQUAL: GLenum = 0x0202;
pub const LEQUAL: GLenum = 0x0203;
pub const GREATER: GLenum = 0x0204;
pub const NOTEQUAL: GLenum = 0x0205;
pub const GEQUAL: GLenum = 0x0206;
pub const ALWAYS: GLenum = 0x0207;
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
pub const SYNC_GPU_COMMANDS_COMPLETE: GLenum = 0x9117;
pub const TIMEOUT_IGNORED: u64 = u64::MAX;
pub const READ_FRAMEBUFFER: GLenum = 0x8CA8;
pub const DRAW_FRAMEBUFFER: GLenum = 0x8CA9;
pub const RENDERBUFFER: GLenum = 0x8D41;
pub const RGBA8: GLenum = 0x8058;
pub const RGBA: GLenum = 0x1908;
pub const EXTENSIONS: GLenum = 0x1F03;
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
pub const DEPTH_ATTACHMENT: GLenum = 0x8D00;
pub const DEPTH_COMPONENT: GLenum = 0x1902;
pub const DEPTH_COMPONENT32F: GLenum = 0x8CAC;
pub const DEPTH_COMPONENT16: GLenum = 0x81A5;
pub const TEXTURE_CUBE_MAP: GLenum = 0x8513;
/// + face index 0..5: +X, -X, +Y, -Y, +Z, -Z
pub const TEXTURE_CUBE_MAP_POSITIVE_X: GLenum = 0x8515;
pub const MAX_SAMPLES: GLenum = 0x8D57;
pub const MAX_TEXTURE_SIZE: GLenum = 0x0D33;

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
    fn Scissor(x: GLint, y: GLint, w: GLsizei, h: GLsizei);
    fn ClearColor(r: GLfloat, g: GLfloat, b: GLfloat, a: GLfloat);
    fn Clear(mask: GLenum);
    fn ColorMask(r: GLboolean, g: GLboolean, b: GLboolean, a: GLboolean);
    fn Enable(cap: GLenum);
    fn Disable(cap: GLenum);
    fn BlendFuncSeparate(a: GLenum, b: GLenum, c: GLenum, d: GLenum);
    fn BlendEquationSeparate(a: GLenum, b: GLenum);
    fn BlendColor(r: GLfloat, g: GLfloat, b: GLfloat, a: GLfloat);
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
    fn Uniform1fv(l: GLint, n: GLsizei, v: *const GLfloat);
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
    fn MapBufferRange(t: GLenum, offset: isize, len: isize, access: GLenum) -> *mut c_void;
    fn UnmapBuffer(t: GLenum) -> GLboolean;
    fn PixelStorei(p: GLenum, v: GLint);
    fn Finish();
    fn Flush();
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
    fn CopyTexImage2D(t: GLenum, level: GLint, ifmt: GLenum, x: GLint, y: GLint, w: GLsizei, h: GLsizei, border: GLint);
    fn CopyTexSubImage2D(t: GLenum, level: GLint, xo: GLint, yo: GLint, x: GLint, y: GLint, w: GLsizei, h: GLsizei);
    fn GetIntegerv(p: GLenum, out: *mut GLint);
    fn IsEnabled(cap: GLenum) -> u8;
    fn DeleteProgram(p: GLuint);
    fn IsProgram(p: GLuint) -> u8;
    fn IsBuffer(b: GLuint) -> u8;
    fn IsTexture(t: GLuint) -> u8;
    fn DrawArraysInstanced(mode: GLenum, first: GLint, count: GLsizei, n: GLsizei);
    fn FenceSync(condition: GLenum, flags: GLuint) -> *mut c_void;
    fn WaitSync(sync: *mut c_void, flags: GLuint, timeout: u64);
    fn ClientWaitSync(sync: *mut c_void, flags: GLuint, timeout: u64) -> GLenum;
    fn DeleteSync(sync: *mut c_void);
}

impl Gl {
    /// How many programs, buffers and textures there are in the context's share group (tests for leaks; names up to
    /// 20000).
    pub fn live_objects(&self) -> [usize; 3] {
        [self.IsProgram, self.IsBuffer, self.IsTexture].map(|is| (1..20_000).filter(|n| unsafe { is(*n) } != 0).count())
    }

    /// A program from a vertex and a fragment shader; a compile or link error is the driver's log.
    pub fn program(&self, vs: &str, fs: &str) -> Result<GLuint, String> {
        let v = self.shader(VERTEX_SHADER, vs, "vertex")?;
        let f = match self.shader(FRAGMENT_SHADER, fs, "fragment") {
            Ok(f) => f,
            Err(e) => {
                unsafe { (self.DeleteShader)(v) };
                return Err(e);
            }
        };
        unsafe {
            let p = (self.CreateProgram)();
            (self.AttachShader)(p, v);
            (self.AttachShader)(p, f);
            (self.LinkProgram)(p);
            (self.DeleteShader)(v);
            (self.DeleteShader)(f);
            let mut ok = 0;
            (self.GetProgramiv)(p, LINK_STATUS, &mut ok);
            if ok == 0 {
                let mut log = vec![0u8; 8192];
                let mut len = 0;
                (self.GetProgramInfoLog)(p, log.len() as i32, &mut len, log.as_mut_ptr() as *mut _);
                (self.DeleteProgram)(p);
                return Err(format!("link: {}", String::from_utf8_lossy(&log[..len.max(0) as usize]).trim()));
            }
            Ok(p)
        }
    }

    fn shader(&self, kind: GLenum, src: &str, what: &str) -> Result<GLuint, String> {
        let c = std::ffi::CString::new(src).map_err(|e| e.to_string())?;
        unsafe {
            let s = (self.CreateShader)(kind);
            (self.ShaderSource)(s, 1, &c.as_ptr(), std::ptr::null());
            (self.CompileShader)(s);
            let mut ok = 0;
            (self.GetShaderiv)(s, COMPILE_STATUS, &mut ok);
            if ok == 0 {
                let mut log = vec![0u8; 8192];
                let mut len = 0;
                (self.GetShaderInfoLog)(s, log.len() as i32, &mut len, log.as_mut_ptr() as *mut _);
                (self.DeleteShader)(s);
                return Err(format!("{} shader: {}", what, String::from_utf8_lossy(&log[..len.max(0) as usize]).trim()));
            }
            Ok(s)
        }
    }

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
/// Patches always render into `fbo`; a window (see `WindowSurface`) shows it scaled.
pub struct OffscreenGlContext {
    pub gl: Gl,
    pub width: i32,
    pub height: i32,
    pub fbo: GLuint,
    /// the offscreen framebuffer's color and depth renderbuffers (shared objects: `destroy` deletes them)
    renderbuffers: [GLuint; 2],
    egl: Egl,
}

type EglGetProc = unsafe extern "C" fn(*const c_char) -> *mut c_void;
type EglCreateWindowSurface = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *const c_int) -> *mut c_void;
type EglMakeCurrent = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void) -> c_uint;
type EglSwapBuffers = unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_uint;
type EglSwapInterval = unsafe extern "C" fn(*mut c_void, c_int) -> c_uint;
type EglGetError = unsafe extern "C" fn() -> c_int;

/// What a window surface and a shared context need from the EGL setup.
#[derive(Clone, Copy)]
struct Egl {
    lib: *mut c_void,
    /// libGLESv2, opened once (a shared context resolves its GL functions from it)
    gles: *mut c_void,
    get_proc: EglGetProc,
    dpy: *mut c_void,
    config: *mut c_void,
    ctx: *mut c_void,
    create_window_surface: EglCreateWindowSurface,
    make_current: EglMakeCurrent,
    swap_buffers: EglSwapBuffers,
    swap_interval: EglSwapInterval,
    error: EglGetError,
}

/// The window system's display, for a context that will draw into windows (Linux: X11).
/// macOS (ANGLE) and headless use None.
#[derive(Clone, Copy)]
pub struct NativeDisplay {
    pub platform: c_uint,
    pub display: *mut c_void,
}

/// GL from several threads: some drivers break when contexts of one share group are used at the
/// same time, or even just interleaved without eglMakeCurrent in between (ANGLE on its OpenGL backend: clears
/// land, draws do not). There each thread takes a turn (`OffscreenGlContext::turn`): the lock, its context made current,
/// and released again at the end of the turn.
pub static SERIALIZE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Tests that use GL take this lock: ANGLE breaks when contexts on test threads interleave (also the tests of
/// crates built on this one).
pub static TEST_LOCK: parking_lot::Mutex<()> = parking_lot::Mutex::new(());
/// A ticket lock (first come, first served): a thread that is behind takes its next turn right after its
/// last one, and an unfair mutex would let it win every time (the others would starve).
static GL_TICKETS: parking_lot::Mutex<(u64, u64)> = parking_lot::Mutex::new((0, 0));
static GL_TURN: parking_lot::Condvar = parking_lot::Condvar::new();

thread_local! {
    /// since when this thread has the turn
    static TURN_SINCE: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) };
}

pub struct SerialGuard(());

impl Drop for SerialGuard {
    fn drop(&mut self) {
        end_turn();
    }
}

fn begin_turn() {
    let mut t = GL_TICKETS.lock();
    let mine = t.0;
    t.0 += 1;
    while t.1 != mine {
        GL_TURN.wait(&mut t);
    }
    TURN_SINCE.set(Some(std::time::Instant::now()));
}

fn end_turn() {
    TURN_SINCE.set(None);
    let mut t = GL_TICKETS.lock();
    t.1 += 1;
    GL_TURN.notify_all();
}

/// What is current on a thread, to put it back.
#[derive(Clone, Copy)]
struct EglCurrent {
    display: unsafe extern "C" fn() -> *mut c_void,
    context: unsafe extern "C" fn() -> *mut c_void,
    surface: unsafe extern "C" fn(c_int) -> *mut c_void,
    make_current: EglMakeCurrent,
}

static EGL_CURRENT: std::sync::OnceLock<EglCurrent> = std::sync::OnceLock::new();

/// The EGL library the first context opened (one per process), for EGL functions outside a context's own setup.
#[derive(Clone, Copy)]
struct EglLib {
    lib: *mut c_void,
    get_proc: EglGetProc,
}
// a dlopen handle and a function pointer, both process-wide
unsafe impl Send for EglLib {}
unsafe impl Sync for EglLib {}
static EGL_LIB: std::sync::OnceLock<EglLib> = std::sync::OnceLock::new();

/// An EGL function (extensions included) of the library the first context opened; null before any context or
/// when there is none.
fn egl_function(name: &str) -> *mut c_void {
    let Some(e) = EGL_LIB.get() else { return std::ptr::null_mut() };
    unsafe {
        let p = dlsym(e.lib, cstr(name).as_ptr());
        if p.is_null() { (e.get_proc)(cstr(name).as_ptr()) } else { p }
    }
}

/// Runs `f`, which uses no GL (it reads a file, decodes, waits for another thread), without this thread's GL turn, so
/// that the others render on; the context is current again afterwards. Just `f` when GL is not serialized.
pub fn without_turn<T>(f: impl FnOnce() -> T) -> T {
    if TURN_SINCE.get().is_none() {
        return f();
    }
    /// takes the turn again, also when `f` panics (the turn's guard ends it then)
    struct Back(Option<(EglCurrent, [*mut c_void; 4])>);
    impl Drop for Back {
        fn drop(&mut self) {
            begin_turn();
            if let Some((e, [dpy, draw, read, ctx])) = self.0 {
                unsafe { (e.make_current)(dpy, draw, read, ctx) };
            }
        }
    }
    let was = EGL_CURRENT.get().and_then(|e| unsafe {
        const DRAW: c_int = 0x3059;
        const READ: c_int = 0x305A;
        let was = [(e.display)(), (e.surface)(DRAW), (e.surface)(READ), (e.context)()];
        if was[3].is_null() {
            return None;
        }
        (e.make_current)(was[0], std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
        Some((*e, was))
    });
    end_turn();
    let _back = Back(was);
    f()
}

/// In long GL work (loading many textures, compiling shaders): lets the threads that wait for a turn go first once this
/// one has had it for a while.
pub fn let_others() {
    const SLICE: std::time::Duration = std::time::Duration::from_millis(3);
    if TURN_SINCE.get().is_some_and(|t| t.elapsed() > SLICE) {
        without_turn(|| ());
    }
}

/// The GL lock, when GL must be serialized (`SERIALIZE`).
pub fn serial() -> Option<SerialGuard> {
    if !SERIALIZE.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    begin_turn();
    Some(SerialGuard(()))
}

/// A context to share textures with, for contexts on other threads (`OffscreenGlContext::new_shared`).
#[derive(Clone, Copy)]
pub struct ShareGroup {
    egl: Egl,
}
// raw EGL handles: the display and config are process-wide, the context is only used as share_context
unsafe impl Send for ShareGroup {}

pub const EGL_PLATFORM_X11_KHR: c_uint = 0x31D5;

/// A window's EGL surface. `present` scales the offscreen frame into it (letterboxed) and swaps.
pub struct WindowSurface {
    surface: *mut c_void,
}
// an EGL surface handle: used by one thread at a time (the one that presents into the window)
unsafe impl Send for WindowSurface {}
unsafe impl Sync for WindowSurface {}

impl OffscreenGlContext {
    pub fn new(width: i32, height: i32) -> Result<OffscreenGlContext, String> {
        Self::create(width, height, None, false)
    }

    /// A context whose config can also draw into windows.
    pub fn for_windows(width: i32, height: i32, native: Option<NativeDisplay>) -> Result<OffscreenGlContext, String> {
        Self::create(width, height, native, true)
    }

    fn create(width: i32, height: i32, native: Option<NativeDisplay>, windows: bool) -> Result<OffscreenGlContext, String> {
        unsafe {
            let egl = open_lib("LATERNA_EGL", &["libEGL.so.1", "libEGL.so", "libEGL.dylib"])?;
            let gles = open_lib("LATERNA_GLES", &["libGLESv2.so.2", "libGLESv2.so", "libGLESv2.dylib"])?;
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

            // Windows: the window system's display if given (X11), else the default display (ANGLE on macOS).
            // Offscreen only: prefer a surfaceless display (no window system needed); fall back to the default display.
            let mut dpy = std::ptr::null_mut();
            let gpd = egl_fn("eglGetPlatformDisplayEXT");
            if !gpd.is_null() {
                let (platform, native_dpy) = match native {
                    Some(n) => (n.platform, n.display),
                    None if !windows => (EGL_PLATFORM_SURFACELESS_MESA, std::ptr::null_mut()),
                    None => (0, std::ptr::null_mut()),
                };
                // macOS: ANGLE picks its OpenGL backend (on Apple's deprecated GL) by default; ask for Metal,
                // which is what Chrome uses and what window surfaces need.
                if cfg!(target_os = "macos") && native.is_none() {
                    const EGL_PLATFORM_ANGLE_ANGLE: c_uint = 0x3202;
                    const EGL_PLATFORM_ANGLE_TYPE_ANGLE: c_int = 0x3203;
                    const EGL_PLATFORM_ANGLE_TYPE_METAL_ANGLE: c_int = 0x3489;
                    type GetPlatformDisplayExt = unsafe extern "C" fn(c_uint, *mut c_void, *const c_int) -> *mut c_void;
                    let attrs = [EGL_PLATFORM_ANGLE_TYPE_ANGLE, EGL_PLATFORM_ANGLE_TYPE_METAL_ANGLE, EGL_NONE];
                    dpy = std::mem::transmute::<_, GetPlatformDisplayExt>(gpd)(EGL_PLATFORM_ANGLE_ANGLE, std::ptr::null_mut(), attrs.as_ptr());
                } else if platform != 0 {
                    dpy = std::mem::transmute::<_, GetPlatformDisplay>(gpd)(platform, native_dpy, std::ptr::null());
                }
            }
            if dpy.is_null() {
                dpy = std::mem::transmute::<_, GetDisplay>(egl_fn("eglGetDisplay"))(std::ptr::null_mut());
            }
            let (mut major, mut minor) = (0, 0);
            if std::mem::transmute::<_, Initialize>(egl_fn("eglInitialize"))(dpy, &mut major, &mut minor) == 0 {
                return Err(format!("eglInitialize failed (0x{:x})", egl_error()));
            }
            std::mem::transmute::<_, BindApi>(egl_fn("eglBindAPI"))(EGL_OPENGL_ES_API);
            // EGL_RENDERABLE_TYPE = EGL_OPENGL_ES3_BIT; EGL_SURFACE_TYPE = 0 (no surface needed) or
            // EGL_WINDOW_BIT with 8-bit RGBA for windows
            let headless_attrs = [0x3040, 0x40, 0x3033, 0, EGL_NONE];
            let window_attrs = [0x3040, 0x40, 0x3033, 0x4, 0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, EGL_NONE];
            let attrs: &[c_int] = if windows { &window_attrs } else { &headless_attrs };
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

            EGL_LIB.get_or_init(|| EglLib { lib: egl, get_proc });
            EGL_CURRENT.get_or_init(|| EglCurrent {
                display: std::mem::transmute(egl_fn("eglGetCurrentDisplay")),
                context: std::mem::transmute(egl_fn("eglGetCurrentContext")),
                surface: std::mem::transmute(egl_fn("eglGetCurrentSurface")),
                make_current: std::mem::transmute(egl_fn("eglMakeCurrent")),
            });
            let gl = Gl::load(&|name| {
                let p = sym(gles, name);
                if p.is_null() { get_proc(cstr(name).as_ptr()) } else { p }
            })?;
            let (fbo, renderbuffers) = offscreen_fbo(&gl, width, height)?;
            let egl = Egl {
                lib: egl,
                gles,
                get_proc,
                dpy,
                config,
                ctx,
                create_window_surface: std::mem::transmute(egl_fn("eglCreateWindowSurface")),
                make_current: std::mem::transmute(egl_fn("eglMakeCurrent")),
                swap_buffers: std::mem::transmute(egl_fn("eglSwapBuffers")),
                swap_interval: std::mem::transmute(egl_fn("eglSwapInterval")),
                error: egl_error,
            };
            Ok(OffscreenGlContext { gl, width, height, fbo, renderbuffers, egl })
        }
    }

    /// A GL or EGL function by name (extension functions included), null when there is none.
    pub fn proc_address(&self, name: &str) -> *mut c_void {
        unsafe { (self.egl.get_proc)(cstr(name).as_ptr()) }
    }

    /// This context's share group: contexts made from it (on other threads) share textures with this one.
    pub fn share_group(&self) -> ShareGroup {
        ShareGroup { egl: self.egl }
    }

    /// A new context in `group` (same display and config), current on the calling thread, with its own
    /// offscreen framebuffer. Textures are shared with every context of the group; framebuffers, VAOs and
    /// the like are not.
    pub fn new_shared(group: &ShareGroup, width: i32, height: i32) -> Result<OffscreenGlContext, String> {
        unsafe {
            let e = group.egl;
            let gles = e.gles;
            let egl_fn = |n: &str| {
                let p = dlsym(e.lib, cstr(n).as_ptr());
                if p.is_null() { (e.get_proc)(cstr(n).as_ptr()) } else { p }
            };
            type CreateContext = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *const c_int) -> *mut c_void;
            let ctx_attrs = [0x3098 /* EGL_CONTEXT_MAJOR_VERSION */, 3, 0x3038];
            let ctx = std::mem::transmute::<_, CreateContext>(egl_fn("eglCreateContext"))(e.dpy, e.config, e.ctx, ctx_attrs.as_ptr());
            if ctx.is_null() {
                return Err(format!("eglCreateContext (shared) failed (0x{:x})", (e.error)()));
            }
            if (e.make_current)(e.dpy, std::ptr::null_mut(), std::ptr::null_mut(), ctx) == 0 {
                return Err(format!("eglMakeCurrent (shared) failed (0x{:x})", (e.error)()));
            }
            let gl = Gl::load(&|name| {
                let p = dlsym(gles, cstr(name).as_ptr());
                if p.is_null() { (e.get_proc)(cstr(name).as_ptr()) } else { p }
            })?;
            let (fbo, renderbuffers) = offscreen_fbo(&gl, width, height)?;
            Ok(OffscreenGlContext { gl, width, height, fbo, renderbuffers, egl: Egl { ctx, ..e } })
        }
    }


    /// An EGL surface for a native window (macOS: a CALayer; X11: the Window id) and makes it current.
    /// `vsync` ties swaps to the display refresh.
    pub fn create_window_surface(&self, native_window: *mut c_void, vsync: bool) -> Result<WindowSurface, String> {
        unsafe {
            let e = &self.egl;
            let surface = (e.create_window_surface)(e.dpy, e.config, native_window, [0x3038].as_ptr());
            if surface.is_null() {
                return Err(format!("eglCreateWindowSurface failed (0x{:x})", (e.error)()));
            }
            if (e.make_current)(e.dpy, surface, surface, e.ctx) == 0 {
                return Err(format!("eglMakeCurrent (window) failed (0x{:x})", (e.error)()));
            }
            (e.swap_interval)(e.dpy, vsync as c_int);
            Ok(WindowSurface { surface })
        }
    }

    /// Scales the offscreen frame into the window's `w`×`h` pixels (keeping its aspect, black bars) and swaps.
    pub fn present(&self, win: &WindowSurface, w: i32, h: i32) -> Result<(), String> {
        self.present_from(win, w, h, self.fbo, self.width, self.height, None)
    }

    /// `present` from any framebuffer of `src_w`×`src_h`; makes the window's surface current first, so
    /// several windows can share the context. `interval`: sets the surface's swap interval first (0: no vsync,
    /// n: every n-th display refresh).
    pub fn present_from(&self, win: &WindowSurface, w: i32, h: i32, src: GLuint, src_w: i32, src_h: i32, interval: Option<i32>) -> Result<(), String> {
        unsafe {
            let e = &self.egl;
            if (e.make_current)(e.dpy, win.surface, win.surface, e.ctx) == 0 {
                return Err(format!("eglMakeCurrent (window) failed (0x{:x})", (e.error)()));
            }
            if let Some(v) = interval {
                (e.swap_interval)(e.dpy, v as c_int);
            }
            let g = &self.gl;
            let scale = (w as f64 / src_w as f64).min(h as f64 / src_h as f64);
            let (dw, dh) = ((src_w as f64 * scale).round() as i32, (src_h as f64 * scale).round() as i32);
            let (dx, dy) = ((w - dw) / 2, (h - dh) / 2);
            (g.BindFramebuffer)(DRAW_FRAMEBUFFER, 0);
            (g.Viewport)(0, 0, w, h);
            (g.ClearColor)(0.0, 0.0, 0.0, 1.0);
            (g.Clear)(COLOR_BUFFER_BIT);
            (g.BindFramebuffer)(READ_FRAMEBUFFER, src);
            (g.BlitFramebuffer)(0, 0, src_w, src_h, dx, dy, dx + dw, dy + dh, COLOR_BUFFER_BIT, LINEAR as GLenum);
            (g.BindFramebuffer)(FRAMEBUFFER, self.fbo);
            if (self.egl.swap_buffers)(self.egl.dpy, win.surface) == 0 {
                return Err(format!("eglSwapBuffers failed (0x{:x})", (self.egl.error)()));
            }
        }
        Ok(())
    }

    pub fn bind_default(&self) {
        unsafe { (self.gl.BindFramebuffer)(FRAMEBUFFER, self.fbo) }
    }

    /// Reads the frame as RGBA, top row first (like a canvas).
    pub fn read_rgba(&self) -> Vec<u8> {
        self.read_rgba_from(self.fbo)
    }

    /// Reads framebuffer `fbo` (this context's size) as RGBA, top row first.
    pub fn read_rgba_from(&self, fbo: GLuint) -> Vec<u8> {
        let (w, h) = (self.width as usize, self.height as usize);
        let mut px = vec![0u8; w * h * 4];
        unsafe {
            (self.gl.BindFramebuffer)(FRAMEBUFFER, fbo);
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

impl OffscreenGlContext {
    /// An EGL function by name (core or extension), null when missing.
    pub fn egl_proc(&self, name: &str) -> *mut c_void {
        unsafe {
            let p = dlsym(self.egl.lib, cstr(name).as_ptr());
            if p.is_null() { (self.egl.get_proc)(cstr(name).as_ptr()) } else { p }
        }
    }

    pub fn egl_display(&self) -> *mut c_void {
        self.egl.dpy
    }

    pub fn egl_error(&self) -> c_int {
        unsafe { (self.egl.error)() }
    }

    /// Makes the context current again without a surface (after another surface was current).
    /// A turn on the GPU when GL is serialized (`SERIALIZE`): until the returned value drops, this context is
    /// current and no other thread uses GL. None (and nothing done) otherwise.
    pub fn turn(&self) -> Option<GlTurn> {
        let g = serial()?;
        self.make_current_surfaceless();
        Some(GlTurn { egl: self.egl, _lock: g })
    }

    /// Frees the offscreen framebuffer and the context (a shared one that is done: a live source). The context
    /// must be current on this thread; nothing is current afterwards.
    pub fn destroy(self) {
        unsafe {
            (self.gl.DeleteFramebuffers)(1, &self.fbo);
            (self.gl.DeleteRenderbuffers)(2, self.renderbuffers.as_ptr());
            (self.gl.Finish)();
            let e = self.egl;
            (e.make_current)(e.dpy, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
            type DestroyContext = unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_uint;
            let p = self.egl_proc("eglDestroyContext");
            if !p.is_null() {
                std::mem::transmute::<_, DestroyContext>(p)(e.dpy, e.ctx);
            }
        }
    }

    /// Unbinds this thread's context (the end of a turn).
    pub fn release_current(&self) {
        unsafe { (self.egl.make_current)(self.egl.dpy, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) };
    }

    pub fn make_current_surfaceless(&self) -> bool {
        unsafe { (self.egl.make_current)(self.egl.dpy, std::ptr::null_mut(), std::ptr::null_mut(), self.egl.ctx) != 0 }
    }
}

/// The offscreen RGBA8 + depth framebuffer every context renders into.
fn offscreen_fbo(gl: &Gl, width: i32, height: i32) -> Result<(GLuint, [GLuint; 2]), String> {
    unsafe {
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
        Ok((fbo, [color, depth]))
    }
}

/// See `OffscreenGlContext::turn`.
pub struct GlTurn {
    egl: Egl,
    _lock: SerialGuard,
}

impl Drop for GlTurn {
    fn drop(&mut self) {
        // releasing the context flushes it; the next turn makes it current again (ANGLE re-syncs its state)
        unsafe { (self.egl.make_current)(self.egl.dpy, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) };
    }
}
