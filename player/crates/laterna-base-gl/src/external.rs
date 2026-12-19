//! Textures on memory GL did not allocate: a plane of an IOSurface (macOS, ANGLE's EGL_ANGLE_iosurface_client_buffer)
//! or of a dma-buf (Linux, EGL_EXT_image_dma_buf_import). GL samples that memory directly; nothing is copied.
//!
//! `External::current()` asks the display of the context current on this thread what it can import; a texture is
//! made per plane and deleted with `ExternalTexture::delete`. The memory must stay alive (and unchanged) until the GPU
//! has finished drawing with the texture: that is the caller's part.

use std::ffi::{c_int, c_uint, c_void};

use crate::{egl_function, GLenum, GLuint, Gl};

/// GL_TEXTURE_RECTANGLE_ANGLE: an IOSurface bound where the display wants rectangle textures (coordinates in pixels)
pub const TEXTURE_RECTANGLE: GLenum = 0x84F5;

const EGL_NONE: c_int = 0x3038;
const EGL_EXTENSIONS: c_int = 0x3055;
const EGL_WIDTH: c_int = 0x3057;
const EGL_HEIGHT: c_int = 0x3056;
const EGL_SURFACE_TYPE: c_int = 0x3033;
const EGL_PBUFFER_BIT: c_int = 0x0001;
const EGL_RENDERABLE_TYPE: c_int = 0x3040;
const EGL_OPENGL_ES3_BIT: c_int = 0x0040;
const EGL_BIND_TO_TEXTURE_RGBA: c_int = 0x303A;
const EGL_TEXTURE_FORMAT: c_int = 0x3080;
const EGL_TEXTURE_TARGET: c_int = 0x3081;
const EGL_TEXTURE_RGBA: c_int = 0x305E;
const EGL_TEXTURE_2D: c_int = 0x305F;
const EGL_BACK_BUFFER: c_int = 0x3084;
const EGL_IOSURFACE_ANGLE: c_uint = 0x3454;
const EGL_IOSURFACE_PLANE_ANGLE: c_int = 0x345A;
const EGL_TEXTURE_RECTANGLE_ANGLE: c_int = 0x345B;
const EGL_TEXTURE_TYPE_ANGLE: c_int = 0x345C;
const EGL_TEXTURE_INTERNAL_FORMAT_ANGLE: c_int = 0x345D;
const EGL_IOSURFACE_USAGE_HINT_ANGLE: c_int = 0x348A;
const EGL_IOSURFACE_READ_HINT_ANGLE: c_int = 0x0001;
const EGL_BIND_TO_TEXTURE_TARGET_ANGLE: c_int = 0x348D;
const EGL_LINUX_DMA_BUF_EXT: c_uint = 0x3270;
const EGL_LINUX_DRM_FOURCC_EXT: c_int = 0x3271;
const EGL_DMA_BUF_PLANE0_FD_EXT: c_int = 0x3272;
const EGL_DMA_BUF_PLANE0_OFFSET_EXT: c_int = 0x3273;
const EGL_DMA_BUF_PLANE0_PITCH_EXT: c_int = 0x3274;
const EGL_DMA_BUF_PLANE0_MODIFIER_LO_EXT: c_int = 0x3443;
const EGL_DMA_BUF_PLANE0_MODIFIER_HI_EXT: c_int = 0x3444;

type Dpy = *mut c_void;
type GetCurrentDisplay = unsafe extern "C" fn() -> Dpy;
type QueryString = unsafe extern "C" fn(Dpy, c_int) -> *const std::ffi::c_char;
type ChooseConfig = unsafe extern "C" fn(Dpy, *const c_int, *mut *mut c_void, c_int, *mut c_int) -> c_uint;
type GetConfigAttrib = unsafe extern "C" fn(Dpy, *mut c_void, c_int, *mut c_int) -> c_uint;
type CreatePbufferFromClientBuffer = unsafe extern "C" fn(Dpy, c_uint, *mut c_void, *mut c_void, *const c_int) -> *mut c_void;
type SurfaceCall = unsafe extern "C" fn(Dpy, *mut c_void, c_int) -> c_uint;
type DestroySurface = unsafe extern "C" fn(Dpy, *mut c_void) -> c_uint;
type CreateImage = unsafe extern "C" fn(Dpy, *mut c_void, c_uint, *mut c_void, *const c_int) -> *mut c_void;
type DestroyImage = unsafe extern "C" fn(Dpy, *mut c_void) -> c_uint;
type ImageTargetTexture = unsafe extern "C" fn(GLenum, *mut c_void);
type GetError = unsafe extern "C" fn() -> c_int;

#[derive(Clone, Copy)]
struct IoSurfaceFns {
    config: *mut c_void,
    /// EGL_TEXTURE_2D or EGL_TEXTURE_RECTANGLE_ANGLE, as the config says
    egl_target: c_int,
    create: CreatePbufferFromClientBuffer,
    bind: SurfaceCall,
    release: SurfaceCall,
    destroy: DestroySurface,
}

#[derive(Clone, Copy)]
struct DmaBufFns {
    create: CreateImage,
    destroy: DestroyImage,
    target_texture: ImageTargetTexture,
    modifiers: bool,
}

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

/// One plane of a dma-buf, as a DRM PRIME export describes it.
#[derive(Clone, Copy, Debug)]
pub struct DmaBufPlane {
    pub fd: i32,
    /// DRM fourcc of this plane alone (R8, GR88, R16, GR1616, …)
    pub fourcc: u32,
    pub width: i32,
    pub height: i32,
    pub offset: u32,
    pub pitch: u32,
    /// the buffer's layout modifier; None: linear or not known
    pub modifier: Option<u64>,
}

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

unsafe fn function<T>(name: &str) -> Option<T> {
    let p = egl_function(name);
    (!p.is_null()).then(|| std::mem::transmute_copy::<*mut c_void, T>(&p))
}

impl External {
    /// What the display of the context current on this thread can import (nothing without a current context).
    pub fn current() -> External {
        let none = External { dpy: std::ptr::null_mut(), error: None, iosurface: None, dmabuf: None };
        unsafe {
            let (Some(current), Some(query)) = (function::<GetCurrentDisplay>("eglGetCurrentDisplay"), function::<QueryString>("eglQueryString")) else {
                return none;
            };
            let dpy = current();
            if dpy.is_null() {
                return none;
            }
            let ext = query(dpy, EGL_EXTENSIONS);
            let ext = if ext.is_null() { String::new() } else { std::ffi::CStr::from_ptr(ext).to_string_lossy().into_owned() };
            let has = |name: &str| ext.split_ascii_whitespace().any(|e| e == name);
            External {
                dpy,
                error: function("eglGetError"),
                iosurface: if has("EGL_ANGLE_iosurface_client_buffer") { iosurface_fns(dpy) } else { None },
                dmabuf: if has("EGL_EXT_image_dma_buf_import") { dmabuf_fns(has("EGL_EXT_image_dma_buf_import_modifiers")) } else { None },
            }
        }
    }

    /// The GL target IOSurface planes bind to (TEXTURE_2D or `TEXTURE_RECTANGLE`); None: they cannot be bound.
    pub fn iosurface_target(&self) -> Option<GLenum> {
        self.iosurface.map(|f| if f.egl_target == EGL_TEXTURE_RECTANGLE_ANGLE { TEXTURE_RECTANGLE } else { crate::TEXTURE_2D })
    }

    /// dma-buf planes can be imported
    pub fn dmabuf(&self) -> bool {
        self.dmabuf.is_some()
    }

    fn egl_error(&self) -> String {
        self.error.map(|e| format!("0x{:x}", unsafe { e() })).unwrap_or_default()
    }

    /// Plane `plane` of an IOSurface as a texture: `width`×`height` texels of `format` / `ty` (GL_RED, GL_RG,
    /// GL_BGRA_EXT, GL_RGBA with UNSIGNED_BYTE, UNSIGNED_SHORT or HALF_FLOAT: the extension's table).
    ///
    /// # Safety
    /// `surface` is an IOSurfaceRef that stays alive while the texture exists; a context of this display is current.
    pub unsafe fn bind_iosurface(&self, g: &Gl, surface: *mut c_void, plane: u32, width: i32, height: i32, format: GLenum, ty: GLenum) -> Result<ExternalTexture, String> {
        let f = self.iosurface.ok_or("EGL_ANGLE_iosurface_client_buffer is missing")?;
        let attrs = [
            EGL_WIDTH, width,
            EGL_HEIGHT, height,
            EGL_IOSURFACE_PLANE_ANGLE, plane as c_int,
            EGL_TEXTURE_TARGET, f.egl_target,
            EGL_TEXTURE_INTERNAL_FORMAT_ANGLE, format as c_int,
            EGL_TEXTURE_FORMAT, EGL_TEXTURE_RGBA,
            EGL_TEXTURE_TYPE_ANGLE, ty as c_int,
            EGL_IOSURFACE_USAGE_HINT_ANGLE, EGL_IOSURFACE_READ_HINT_ANGLE,
            EGL_NONE,
        ];
        let pbuffer = (f.create)(self.dpy, EGL_IOSURFACE_ANGLE, surface, f.config, attrs.as_ptr());
        if pbuffer.is_null() {
            return Err(format!("eglCreatePbufferFromClientBuffer (plane {plane}, {width}×{height}, format 0x{format:x}) failed ({})", self.egl_error()));
        }
        let target = self.iosurface_target().unwrap_or(crate::TEXTURE_2D);
        let tex = new_texture(g, target);
        if (f.bind)(self.dpy, pbuffer, EGL_BACK_BUFFER) == 0 {
            let e = self.egl_error();
            (g.BindTexture)(target, 0);
            (g.DeleteTextures)(1, &tex);
            (f.destroy)(self.dpy, pbuffer);
            return Err(format!("eglBindTexImage failed ({e})"));
        }
        (g.BindTexture)(target, 0);
        Ok(ExternalTexture { tex, target, binding: Binding::Pbuffer(pbuffer), egl: *self })
    }

    /// One plane of a dma-buf as a TEXTURE_2D.
    ///
    /// # Safety
    /// `plane.fd` stays open while the texture exists; a context of this display is current.
    pub unsafe fn import_dmabuf(&self, g: &Gl, plane: &DmaBufPlane) -> Result<ExternalTexture, String> {
        let f = self.dmabuf.ok_or("EGL_EXT_image_dma_buf_import is missing")?;
        let mut attrs = vec![
            EGL_WIDTH, plane.width,
            EGL_HEIGHT, plane.height,
            EGL_LINUX_DRM_FOURCC_EXT, plane.fourcc as c_int,
            EGL_DMA_BUF_PLANE0_FD_EXT, plane.fd,
            EGL_DMA_BUF_PLANE0_OFFSET_EXT, plane.offset as c_int,
            EGL_DMA_BUF_PLANE0_PITCH_EXT, plane.pitch as c_int,
        ];
        if let (Some(m), true) = (plane.modifier, f.modifiers) {
            attrs.extend([EGL_DMA_BUF_PLANE0_MODIFIER_LO_EXT, (m & 0xffff_ffff) as u32 as c_int, EGL_DMA_BUF_PLANE0_MODIFIER_HI_EXT, (m >> 32) as u32 as c_int]);
        }
        attrs.push(EGL_NONE);
        let image = (f.create)(self.dpy, std::ptr::null_mut(), EGL_LINUX_DMA_BUF_EXT, std::ptr::null_mut(), attrs.as_ptr());
        if image.is_null() {
            return Err(format!("eglCreateImageKHR (dma-buf {:?}) failed ({})", fourcc_name(plane.fourcc), self.egl_error()));
        }
        let tex = new_texture(g, crate::TEXTURE_2D);
        for _ in 0..16 {
            if (g.GetError)() == 0 {
                break;
            }
        }
        (f.target_texture)(crate::TEXTURE_2D, image);
        (g.BindTexture)(crate::TEXTURE_2D, 0);
        if (g.GetError)() != 0 {
            (g.DeleteTextures)(1, &tex);
            (f.destroy)(self.dpy, image);
            return Err("glEGLImageTargetTexture2DOES failed".into());
        }
        Ok(ExternalTexture { tex, target: crate::TEXTURE_2D, binding: Binding::Image(image), egl: *self })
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

unsafe fn new_texture(g: &Gl, target: GLenum) -> GLuint {
    let mut tex = 0;
    (g.GenTextures)(1, &mut tex);
    (g.BindTexture)(target, tex);
    for (p, v) in [(crate::TEXTURE_MIN_FILTER, crate::NEAREST), (crate::TEXTURE_MAG_FILTER, crate::NEAREST), (crate::TEXTURE_WRAP_S, crate::CLAMP_TO_EDGE), (crate::TEXTURE_WRAP_T, crate::CLAMP_TO_EDGE)] {
        (g.TexParameteri)(target, p, v);
    }
    tex
}

unsafe fn iosurface_fns(dpy: Dpy) -> Option<IoSurfaceFns> {
    let choose: ChooseConfig = function("eglChooseConfig")?;
    let attrib: GetConfigAttrib = function("eglGetConfigAttrib")?;
    let want = [EGL_SURFACE_TYPE, EGL_PBUFFER_BIT, EGL_BIND_TO_TEXTURE_RGBA, 1, EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT, EGL_NONE];
    let (mut config, mut n) = (std::ptr::null_mut(), 0);
    if choose(dpy, want.as_ptr(), &mut config, 1, &mut n) == 0 || n == 0 {
        return None;
    }
    let mut egl_target = EGL_TEXTURE_2D;
    if attrib(dpy, config, EGL_BIND_TO_TEXTURE_TARGET_ANGLE, &mut egl_target) == 0 {
        egl_target = EGL_TEXTURE_2D;
    }
    if egl_target != EGL_TEXTURE_2D && egl_target != EGL_TEXTURE_RECTANGLE_ANGLE {
        return None;
    }
    Some(IoSurfaceFns {
        config,
        egl_target,
        create: function("eglCreatePbufferFromClientBuffer")?,
        bind: function("eglBindTexImage")?,
        release: function("eglReleaseTexImage")?,
        destroy: function("eglDestroySurface")?,
    })
}

unsafe fn dmabuf_fns(modifiers: bool) -> Option<DmaBufFns> {
    Some(DmaBufFns {
        create: function("eglCreateImageKHR")?,
        destroy: function("eglDestroyImageKHR")?,
        target_texture: function("glEGLImageTargetTexture2DOES")?,
        modifiers,
    })
}

fn fourcc_name(f: u32) -> String {
    f.to_le_bytes().iter().map(|&b| b as char).collect()
}
