//! EGL: a display, a config and a context, made current on the calling thread; what is current, to put it back.

use std::ffi::{c_int, c_uint, c_void};
use std::sync::OnceLock;

use crate::dl::{self, EglGetProc};
use crate::Gl;

type EglCreateWindowSurface = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *const c_int) -> *mut c_void;
pub(crate) type EglMakeCurrent = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void) -> c_uint;
type EglSwapBuffers = unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_uint;
type EglSwapInterval = unsafe extern "C" fn(*mut c_void, c_int) -> c_uint;
type EglGetError = unsafe extern "C" fn() -> c_int;
type CreateContext = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *const c_int) -> *mut c_void;

pub(crate) const EGL_NONE: c_int = 0x3038;
const EGL_CONTEXT_MAJOR_VERSION: c_int = 0x3098;

pub const EGL_PLATFORM_X11_KHR: c_uint = 0x31D5;

/// The window system's display, for a context that will draw into windows (Linux: X11).
/// macOS (ANGLE) and headless use None.
#[derive(Clone, Copy)]
pub struct NativeDisplay {
    pub platform: c_uint,
    pub display: *mut c_void,
}

/// One context's EGL: what a window surface and a shared context need from the setup.
#[derive(Clone, Copy)]
pub(crate) struct Egl {
    pub(crate) lib: *mut c_void,
    /// libGLESv2, opened once (a shared context resolves its GL functions from it)
    pub(crate) gles: *mut c_void,
    pub(crate) get_proc: EglGetProc,
    pub(crate) dpy: *mut c_void,
    pub(crate) config: *mut c_void,
    pub(crate) ctx: *mut c_void,
    pub(crate) create_window_surface: EglCreateWindowSurface,
    pub(crate) make_current: EglMakeCurrent,
    pub(crate) swap_buffers: EglSwapBuffers,
    pub(crate) swap_interval: EglSwapInterval,
    pub(crate) error: EglGetError,
}

/// What is current on a thread, to put it back.
#[derive(Clone, Copy)]
pub(crate) struct EglCurrent {
    pub(crate) display: unsafe extern "C" fn() -> *mut c_void,
    pub(crate) context: unsafe extern "C" fn() -> *mut c_void,
    pub(crate) surface: unsafe extern "C" fn(c_int) -> *mut c_void,
    pub(crate) make_current: EglMakeCurrent,
}

pub(crate) static EGL_CURRENT: OnceLock<EglCurrent> = OnceLock::new();

/// The EGL library the first context opened (one per process), for EGL functions outside a context's own setup.
#[derive(Clone, Copy)]
struct EglLib {
    lib: *mut c_void,
    get_proc: EglGetProc,
}
// a dlopen handle and a function pointer, both process-wide
unsafe impl Send for EglLib {}
unsafe impl Sync for EglLib {}
static EGL_LIB: OnceLock<EglLib> = OnceLock::new();

/// An EGL function (extensions included) of the library the first context opened; null before any context or
/// when there is none.
pub(crate) fn egl_function(name: &str) -> *mut c_void {
    let Some(egl) = EGL_LIB.get() else { return std::ptr::null_mut() };
    dl::function(egl.lib, egl.get_proc, name)
}

impl Egl {
    /// Opens the libraries, a display, a GLES3 config (`windows`: one that can also draw into windows) and a
    /// context, current on this thread.
    pub(crate) fn open(native: Option<NativeDisplay>, windows: bool) -> Result<Egl, String> {
        type GetPlatformDisplay = unsafe extern "C" fn(c_uint, *mut c_void, *const isize) -> *mut c_void;
        type GetDisplay = unsafe extern "C" fn(*mut c_void) -> *mut c_void;
        type Initialize = unsafe extern "C" fn(*mut c_void, *mut c_int, *mut c_int) -> c_uint;
        type BindApi = unsafe extern "C" fn(c_uint) -> c_uint;
        type ChooseConfig = unsafe extern "C" fn(*mut c_void, *const c_int, *mut *mut c_void, c_int, *mut c_int) -> c_uint;
        const EGL_PLATFORM_SURFACELESS_MESA: c_uint = 0x31DD;
        const EGL_OPENGL_ES_API: c_uint = 0x30A0;

        let lib = dl::open_lib("LATERNA_EGL", &["libEGL.so.1", "libEGL.so", "libEGL.dylib"])?;
        let gles = dl::open_lib("LATERNA_GLES", &["libGLESv2.so.2", "libGLESv2.so", "libGLESv2.dylib"])?;
        unsafe {
            let get_proc: EglGetProc = std::mem::transmute(dl::symbol(lib, "eglGetProcAddress"));
            let egl_fn = |name: &str| dl::function(lib, get_proc, name);
            let egl_error: EglGetError = std::mem::transmute(egl_fn("eglGetError"));

            // Windows: the window system's display if given (X11), else the default display (ANGLE on macOS).
            // Offscreen only: prefer a surfaceless display (no window system needed); fall back to the default display.
            let mut dpy = std::ptr::null_mut();
            let get_platform_display = egl_fn("eglGetPlatformDisplayEXT");
            if !get_platform_display.is_null() {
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
                    let get = std::mem::transmute::<_, GetPlatformDisplayExt>(get_platform_display);
                    dpy = get(EGL_PLATFORM_ANGLE_ANGLE, std::ptr::null_mut(), attrs.as_ptr());
                } else if platform != 0 {
                    let get = std::mem::transmute::<_, GetPlatformDisplay>(get_platform_display);
                    dpy = get(platform, native_dpy, std::ptr::null());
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
            let mut found = 0;
            let choose_config = std::mem::transmute::<_, ChooseConfig>(egl_fn("eglChooseConfig"));
            if choose_config(dpy, attrs.as_ptr(), &mut config, 1, &mut found) == 0 || found == 0 {
                return Err(format!("eglChooseConfig found no GLES3 config (0x{:x})", egl_error()));
            }
            let ctx_attrs = [EGL_CONTEXT_MAJOR_VERSION, 3, EGL_NONE];
            let create_context = std::mem::transmute::<_, CreateContext>(egl_fn("eglCreateContext"));
            let ctx = create_context(dpy, config, std::ptr::null_mut(), ctx_attrs.as_ptr());
            if ctx.is_null() {
                return Err(format!("eglCreateContext failed (0x{:x})", egl_error()));
            }
            let make_current: EglMakeCurrent = std::mem::transmute(egl_fn("eglMakeCurrent"));
            if make_current(dpy, std::ptr::null_mut(), std::ptr::null_mut(), ctx) == 0 {
                return Err(format!("eglMakeCurrent failed (0x{:x})", egl_error()));
            }

            EGL_LIB.get_or_init(|| EglLib { lib, get_proc });
            EGL_CURRENT.get_or_init(|| EglCurrent {
                display: std::mem::transmute(egl_fn("eglGetCurrentDisplay")),
                context: std::mem::transmute(egl_fn("eglGetCurrentContext")),
                surface: std::mem::transmute(egl_fn("eglGetCurrentSurface")),
                make_current,
            });
            Ok(Egl {
                lib,
                gles,
                get_proc,
                dpy,
                config,
                ctx,
                create_window_surface: std::mem::transmute(egl_fn("eglCreateWindowSurface")),
                make_current,
                swap_buffers: std::mem::transmute(egl_fn("eglSwapBuffers")),
                swap_interval: std::mem::transmute(egl_fn("eglSwapInterval")),
                error: egl_error,
            })
        }
    }

    /// Another context sharing this one's objects (same display and config), current on this thread.
    pub(crate) fn shared(&self) -> Result<Egl, String> {
        self.another(self.ctx)
    }

    /// Another context of the same display and config that shares nothing, current on this thread.
    pub(crate) fn apart(&self) -> Result<Egl, String> {
        self.another(std::ptr::null_mut())
    }

    fn another(&self, shares_with: *mut c_void) -> Result<Egl, String> {
        unsafe {
            let create_context = std::mem::transmute::<_, CreateContext>(self.function("eglCreateContext"));
            let ctx_attrs = [EGL_CONTEXT_MAJOR_VERSION, 3, EGL_NONE];
            let ctx = create_context(self.dpy, self.config, shares_with, ctx_attrs.as_ptr());
            if ctx.is_null() {
                return Err(format!("eglCreateContext (another) failed (0x{:x})", (self.error)()));
            }
            if (self.make_current)(self.dpy, std::ptr::null_mut(), std::ptr::null_mut(), ctx) == 0 {
                return Err(format!("eglMakeCurrent (another) failed (0x{:x})", (self.error)()));
            }
            Ok(Egl { ctx, ..*self })
        }
    }

    /// GL's functions, from libGLESv2 or else eglGetProcAddress.
    pub(crate) fn load_gl(&self) -> Result<Gl, String> {
        unsafe { Gl::load(&|name| dl::function(self.gles, self.get_proc, name)) }
    }

    /// An EGL function by name (core or extension), null when missing.
    pub(crate) fn function(&self, name: &str) -> *mut c_void {
        dl::function(self.lib, self.get_proc, name)
    }

    /// Makes nothing current on this thread.
    pub(crate) fn release_current(&self) {
        unsafe { (self.make_current)(self.dpy, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) };
    }
}
