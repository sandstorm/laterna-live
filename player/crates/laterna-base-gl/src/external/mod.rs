//! Textures on memory GL did not allocate: a plane of an IOSurface (macOS, ANGLE's EGL_ANGLE_iosurface_client_buffer)
//! or of a dma-buf (Linux, EGL_EXT_image_dma_buf_import). GL samples that memory directly; nothing is copied.
//!
//! `External::current()` asks the display of the context current on this thread what it can import; a texture is
//! made per plane and deleted with `ExternalTexture::delete`. The memory must stay alive (and unchanged) until the GPU
//! has finished drawing with the texture: that is the caller's part.
//!
//! iosurface.rs and dmabuf.rs are the two ways in; both make an `ExternalTexture`.

use std::ffi::{c_int, c_void};

use crate::{egl_function, GLenum, GLuint, Gl};

mod dmabuf;
mod iosurface;

pub use dmabuf::DmaBufPlane;
pub use iosurface::TEXTURE_RECTANGLE;

use dmabuf::{dmabuf_fns, DmaBufFns};
use iosurface::{iosurface_fns, IoSurfaceFns, EGL_BACK_BUFFER};

const EGL_NONE: c_int = 0x3038;
const EGL_EXTENSIONS: c_int = 0x3055;
const EGL_WIDTH: c_int = 0x3057;
const EGL_HEIGHT: c_int = 0x3056;

type Dpy = *mut c_void;
type GetCurrentDisplay = unsafe extern "C" fn() -> Dpy;
type QueryString = unsafe extern "C" fn(Dpy, c_int) -> *const std::ffi::c_char;
type GetError = unsafe extern "C" fn() -> c_int;

/// What the current display can import, and the EGL functions for it.
#[derive(Clone, Copy)]
pub struct External {
    dpy: Dpy,
    error: Option<GetError>,
    iosurface: Option<IoSurfaceFns>,
    dmabuf: Option<DmaBufFns>,
}
// EGL handles of the process-wide display
unsafe impl Send for External {}

enum Binding {
    Pbuffer(*mut c_void),
    Image(*mut c_void),
}

/// A GL texture on external memory (`target`: TEXTURE_2D or `TEXTURE_RECTANGLE`).
pub struct ExternalTexture {
    pub tex: GLuint,
    pub target: GLenum,
    binding: Binding,
    egl: External,
}
// a GL name and EGL handles: deleted on the thread of a context in the same share group
unsafe impl Send for ExternalTexture {}

/// An EGL function of the current library as type `T`, None when there is none.
unsafe fn function<T>(name: &str) -> Option<T> {
    let p = egl_function(name);
    (!p.is_null()).then(|| std::mem::transmute_copy::<*mut c_void, T>(&p))
}

impl External {
    /// What the display of the context current on this thread can import (nothing without a current context).
    pub fn current() -> External {
        let none = External { dpy: std::ptr::null_mut(), error: None, iosurface: None, dmabuf: None };
        unsafe {
            let current_display = function::<GetCurrentDisplay>("eglGetCurrentDisplay");
            let query = function::<QueryString>("eglQueryString");
            let (Some(current_display), Some(query)) = (current_display, query) else {
                return none;
            };
            let dpy = current_display();
            if dpy.is_null() {
                return none;
            }
            let extensions = query(dpy, EGL_EXTENSIONS);
            let extensions =
                if extensions.is_null() { String::new() } else { std::ffi::CStr::from_ptr(extensions).to_string_lossy().into_owned() };
            let has = |name: &str| extensions.split_ascii_whitespace().any(|e| e == name);
            External {
                dpy,
                error: function("eglGetError"),
                iosurface: if has("EGL_ANGLE_iosurface_client_buffer") { iosurface_fns(dpy) } else { None },
                dmabuf: if has("EGL_EXT_image_dma_buf_import") {
                    dmabuf_fns(has("EGL_EXT_image_dma_buf_import_modifiers"))
                } else {
                    None
                },
            }
        }
    }

    fn egl_error(&self) -> String {
        self.error.map(|e| format!("0x{:x}", unsafe { e() })).unwrap_or_default()
    }
}

impl ExternalTexture {
    /// Deletes the texture and lets go of the external memory (a context of the share group is current).
    pub fn delete(self, g: &Gl) {
        unsafe {
            match self.binding {
                Binding::Pbuffer(p) => {
                    if let Some(f) = self.egl.iosurface {
                        (f.release)(self.egl.dpy, p, EGL_BACK_BUFFER);
                        (f.destroy)(self.egl.dpy, p);
                    }
                }
                Binding::Image(i) => {
                    if let Some(f) = self.egl.dmabuf {
                        (f.destroy)(self.egl.dpy, i);
                    }
                }
            }
            (g.DeleteTextures)(1, &self.tex);
        }
    }
}

/// A texture for external memory: nearest filtering, clamped to the edge.
unsafe fn new_texture(g: &Gl, target: GLenum) -> GLuint {
    let mut tex = 0;
    (g.GenTextures)(1, &mut tex);
    (g.BindTexture)(target, tex);
    let parameters = [
        (crate::TEXTURE_MIN_FILTER, crate::NEAREST),
        (crate::TEXTURE_MAG_FILTER, crate::NEAREST),
        (crate::TEXTURE_WRAP_S, crate::CLAMP_TO_EDGE),
        (crate::TEXTURE_WRAP_T, crate::CLAMP_TO_EDGE),
    ];
    for (parameter, value) in parameters {
        (g.TexParameteri)(target, parameter, value);
    }
    tex
}
