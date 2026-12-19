//! macOS: a plane of an IOSurface as a texture (ANGLE's EGL_ANGLE_iosurface_client_buffer: a pbuffer on the
//! IOSurface, bound to a texture).

use std::ffi::{c_int, c_uint, c_void};

use super::{function, new_texture, Binding, Dpy, External, ExternalTexture, EGL_HEIGHT, EGL_NONE, EGL_WIDTH};
use crate::{GLenum, Gl};

/// GL_TEXTURE_RECTANGLE_ANGLE: an IOSurface bound where the display wants rectangle textures (coordinates in pixels)
pub const TEXTURE_RECTANGLE: GLenum = 0x84F5;

const EGL_SURFACE_TYPE: c_int = 0x3033;
const EGL_PBUFFER_BIT: c_int = 0x0001;
const EGL_RENDERABLE_TYPE: c_int = 0x3040;
const EGL_OPENGL_ES3_BIT: c_int = 0x0040;
const EGL_BIND_TO_TEXTURE_RGBA: c_int = 0x303A;
const EGL_TEXTURE_FORMAT: c_int = 0x3080;
const EGL_TEXTURE_TARGET: c_int = 0x3081;
const EGL_TEXTURE_RGBA: c_int = 0x305E;
const EGL_TEXTURE_2D: c_int = 0x305F;
pub(super) const EGL_BACK_BUFFER: c_int = 0x3084;
const EGL_IOSURFACE_ANGLE: c_uint = 0x3454;
const EGL_IOSURFACE_PLANE_ANGLE: c_int = 0x345A;
const EGL_TEXTURE_RECTANGLE_ANGLE: c_int = 0x345B;
const EGL_TEXTURE_TYPE_ANGLE: c_int = 0x345C;
const EGL_TEXTURE_INTERNAL_FORMAT_ANGLE: c_int = 0x345D;
const EGL_IOSURFACE_USAGE_HINT_ANGLE: c_int = 0x348A;
const EGL_IOSURFACE_READ_HINT_ANGLE: c_int = 0x0001;
const EGL_BIND_TO_TEXTURE_TARGET_ANGLE: c_int = 0x348D;

type ChooseConfig = unsafe extern "C" fn(Dpy, *const c_int, *mut *mut c_void, c_int, *mut c_int) -> c_uint;
type GetConfigAttrib = unsafe extern "C" fn(Dpy, *mut c_void, c_int, *mut c_int) -> c_uint;
type CreatePbufferFromClientBuffer = unsafe extern "C" fn(Dpy, c_uint, *mut c_void, *mut c_void, *const c_int) -> *mut c_void;
type SurfaceCall = unsafe extern "C" fn(Dpy, *mut c_void, c_int) -> c_uint;
type DestroySurface = unsafe extern "C" fn(Dpy, *mut c_void) -> c_uint;

/// The display's config for IOSurface pbuffers and the EGL functions to use them.
#[derive(Clone, Copy)]
pub(super) struct IoSurfaceFns {
    config: *mut c_void,
    /// EGL_TEXTURE_2D or EGL_TEXTURE_RECTANGLE_ANGLE, as the config says
    egl_target: c_int,
    create: CreatePbufferFromClientBuffer,
    bind: SurfaceCall,
    pub(super) release: SurfaceCall,
    pub(super) destroy: DestroySurface,
}

/// None when the display has no config whose pbuffers bind to a 2D or rectangle texture.
pub(super) unsafe fn iosurface_fns(dpy: Dpy) -> Option<IoSurfaceFns> {
    let choose: ChooseConfig = function("eglChooseConfig")?;
    let attrib: GetConfigAttrib = function("eglGetConfigAttrib")?;
    let want = [EGL_SURFACE_TYPE, EGL_PBUFFER_BIT, EGL_BIND_TO_TEXTURE_RGBA, 1, EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT, EGL_NONE];
    let (mut config, mut found) = (std::ptr::null_mut(), 0);
    if choose(dpy, want.as_ptr(), &mut config, 1, &mut found) == 0 || found == 0 {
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

impl External {
    /// The GL target IOSurface planes bind to (TEXTURE_2D or `TEXTURE_RECTANGLE`); None: they cannot be bound.
    pub fn iosurface_target(&self) -> Option<GLenum> {
        self.iosurface.map(|fns| if fns.egl_target == EGL_TEXTURE_RECTANGLE_ANGLE { TEXTURE_RECTANGLE } else { crate::TEXTURE_2D })
    }

    /// Plane `plane` of an IOSurface as a texture: `width`×`height` texels of `format` / `ty` (GL_RED, GL_RG,
    /// GL_BGRA_EXT, GL_RGBA with UNSIGNED_BYTE, UNSIGNED_SHORT or HALF_FLOAT: the extension's table).
    ///
    /// # Safety
    /// `surface` is an IOSurfaceRef that stays alive while the texture exists; a context of this display is current.
    pub unsafe fn bind_iosurface(&self, g: &Gl, surface: *mut c_void, plane: u32, width: i32, height: i32, format: GLenum, ty: GLenum) -> Result<ExternalTexture, String> {
        let fns = self.iosurface.ok_or("EGL_ANGLE_iosurface_client_buffer is missing")?;
        let attrs = [
            EGL_WIDTH, width,
            EGL_HEIGHT, height,
            EGL_IOSURFACE_PLANE_ANGLE, plane as c_int,
            EGL_TEXTURE_TARGET, fns.egl_target,
            EGL_TEXTURE_INTERNAL_FORMAT_ANGLE, format as c_int,
            EGL_TEXTURE_FORMAT, EGL_TEXTURE_RGBA,
            EGL_TEXTURE_TYPE_ANGLE, ty as c_int,
            EGL_IOSURFACE_USAGE_HINT_ANGLE, EGL_IOSURFACE_READ_HINT_ANGLE,
            EGL_NONE,
        ];
        let pbuffer = (fns.create)(self.dpy, EGL_IOSURFACE_ANGLE, surface, fns.config, attrs.as_ptr());
        if pbuffer.is_null() {
            return Err(format!("eglCreatePbufferFromClientBuffer (plane {plane}, {width}×{height}, format 0x{format:x}) failed ({})", self.egl_error()));
        }
        let target = self.iosurface_target().unwrap_or(crate::TEXTURE_2D);
        let tex = new_texture(g, target);
        if (fns.bind)(self.dpy, pbuffer, EGL_BACK_BUFFER) == 0 {
            let e = self.egl_error();
            (g.BindTexture)(target, 0);
            (g.DeleteTextures)(1, &tex);
            (fns.destroy)(self.dpy, pbuffer);
            return Err(format!("eglBindTexImage failed ({e})"));
        }
        (g.BindTexture)(target, 0);
        Ok(ExternalTexture { tex, target, binding: Binding::Pbuffer(pbuffer), egl: *self })
    }
}
