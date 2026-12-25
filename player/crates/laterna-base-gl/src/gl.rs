//! `Gl`: the GL ES 3 entry points as function pointers, and helpers to compile programs and read strings.

use std::ffi::{c_char, c_void};
use std::time::{Duration, Instant};

use crate::{GLboolean, GLenum, GLfloat, GLint, GLsizei, GLuint, COMPILE_STATUS, COMPLETION_STATUS, EXTENSIONS, FRAGMENT_SHADER, LINK_STATUS, VERTEX_SHADER};

/// After this the driver is asked all the same.
const LONGEST_COMPILE: Duration = Duration::from_secs(30);

macro_rules! gl_api {
    ($( fn $name:ident ( $($arg:ident : $ty:ty),* ) $(-> $ret:ty)? ; )*) => {
        /// GL ES 3 entry points, resolved at startup.
        #[derive(Clone, Copy)]
        pub struct Gl { $( pub $name: unsafe extern "C" fn($($ty),*) $(-> $ret)?, )* }
        impl Gl {
            pub(crate) unsafe fn load(get: &dyn Fn(&str) -> *mut c_void) -> Result<Gl, String> {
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
            if !self.linked(p) {
                let mut log = vec![0u8; 8192];
                let mut len = 0;
                (self.GetProgramInfoLog)(p, log.len() as i32, &mut len, log.as_mut_ptr() as *mut _);
                (self.DeleteProgram)(p);
                return Err(format!("link: {}", String::from_utf8_lossy(&log[..len.max(0) as usize]).trim()));
            }
            Ok(p)
        }
    }

    /// Whether `shader` compiled, once the driver is done with it.
    pub fn compiled(&self, shader: GLuint) -> bool {
        self.when_done(COMPILE_STATUS, |what, out| unsafe { (self.GetShaderiv)(shader, what, out) })
    }

    /// Whether `program` linked, once the driver is done with it.
    pub fn linked(&self, program: GLuint) -> bool {
        self.when_done(LINK_STATUS, |what, out| unsafe { (self.GetProgramiv)(program, what, out) })
    }

    /// The `status`, asked for only when the driver says it is done (where it can say so): asked before, the driver waits, and
    /// with it every other thread of the share group that wants to draw.
    fn when_done(&self, status: GLenum, ask: impl Fn(GLenum, *mut GLint)) -> bool {
        let ask = |what| {
            let mut answer = 0;
            ask(what, &mut answer);
            answer != 0
        };
        if self.string(EXTENSIONS).contains("GL_KHR_parallel_shader_compile") {
            let began = Instant::now();
            while !ask(COMPLETION_STATUS) && began.elapsed() < LONGEST_COMPILE {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        ask(status)
    }

    fn shader(&self, kind: GLenum, src: &str, what: &str) -> Result<GLuint, String> {
        let c = std::ffi::CString::new(src).map_err(|e| e.to_string())?;
        unsafe {
            let s = (self.CreateShader)(kind);
            (self.ShaderSource)(s, 1, &c.as_ptr(), std::ptr::null());
            (self.CompileShader)(s);
            if !self.compiled(s) {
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
