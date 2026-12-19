//! An IOSurface wrapped by ANGLE as a pbuffer (EGL_ANGLE_iosurface_client_buffer), bound to a GL texture with a
//! framebuffer on it: GL draws straight into the surface the clients read.

use std::ffi::{c_int, c_void};

use laterna_base_gl::{self as gl, GLenum, GLuint, OffscreenGlContext};

use crate::ffi::IoSurface;

const EGL_IOSURFACE_ANGLE: c_int = 0x3454;
const EGL_IOSURFACE_PLANE_ANGLE: c_int = 0x345A;
const EGL_TEXTURE_RECTANGLE_ANGLE: c_int = 0x345B;
const EGL_TEXTURE_TYPE_ANGLE: c_int = 0x345C;
const EGL_TEXTURE_INTERNAL_FORMAT_ANGLE: c_int = 0x345D;
const EGL_BIND_TO_TEXTURE_TARGET_ANGLE: c_int = 0x348D;
const EGL_WIDTH: c_int = 0x3057;
const EGL_HEIGHT: c_int = 0x3056;
const EGL_TEXTURE_FORMAT: c_int = 0x3080;
const EGL_TEXTURE_TARGET: c_int = 0x3081;
const EGL_TEXTURE_RGBA: c_int = 0x305E;
const EGL_TEXTURE_2D: c_int = 0x305F;
const EGL_BACK_BUFFER: c_int = 0x3084;
const EGL_NONE: c_int = 0x3038;
const GL_TEXTURE_RECTANGLE_ANGLE: GLenum = 0x84F5;
const GL_BGRA_EXT: c_int = 0x80E1;

type ChooseConfig = unsafe extern "C" fn(*mut c_void, *const c_int, *mut *mut c_void, c_int, *mut c_int) -> u32;
type GetConfigAttrib = unsafe extern "C" fn(*mut c_void, *mut c_void, c_int, *mut c_int) -> u32;
type CreatePbufferFromClientBuffer = unsafe extern "C" fn(*mut c_void, c_int, *mut c_void, *mut c_void, *const c_int) -> *mut c_void;
type SurfaceFn = unsafe extern "C" fn(*mut c_void, *mut c_void, c_int) -> u32;
type DestroySurface = unsafe extern "C" fn(*mut c_void, *mut c_void) -> u32;

/// An IOSurface wrapped as a GL texture with a framebuffer on it.
pub(crate) struct BoundSurface {
    surface: IoSurface,
    pbuffer: *mut c_void,
    tex: GLuint,
    pub(crate) fbo: GLuint,
    pub(crate) width: i32,
    pub(crate) height: i32,
}

/// An EGL function of the context's display, or an error naming it.
fn egl_function(ctx: &OffscreenGlContext, name: &str) -> Result<*mut c_void, String> {
    let function = ctx.egl_proc(name);
    if function.is_null() {
        Err(format!("EGL: {} missing", name))
    } else {
        Ok(function)
    }
}

impl BoundSurface {
    /// Takes over our reference to `surface` (released with the binding, or here on an error).
    pub(crate) fn new(ctx: &OffscreenGlContext, surface: IoSurface) -> Result<BoundSurface, String> {
        unsafe {
            let (width, height) = (surface.width() as i32, surface.height() as i32);
            let dpy = ctx.egl_display();
            let choose: ChooseConfig = std::mem::transmute(egl_function(ctx, "eglChooseConfig")?);
            let attrib: GetConfigAttrib = std::mem::transmute(egl_function(ctx, "eglGetConfigAttrib")?);
            let create: CreatePbufferFromClientBuffer = std::mem::transmute(egl_function(ctx, "eglCreatePbufferFromClientBuffer")?);
            let bind: SurfaceFn = std::mem::transmute(egl_function(ctx, "eglBindTexImage")?);
            // ES3, pbuffer, bindable to an RGBA texture, 8-bit RGBA
            let attrs = [0x3040, 0x40, 0x3033, 0x1, 0x303A, 1, 0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, EGL_NONE];
            let (mut config, mut found) = (std::ptr::null_mut(), 0);
            if choose(dpy, attrs.as_ptr(), &mut config, 1, &mut found) == 0 || found == 0 {
                surface.release();
                return Err("EGL: no pbuffer config that binds to RGBA textures".into());
            }
            // ANGLE binds IOSurfaces to rectangle textures unless the config says 2D
            let mut egl_target = EGL_TEXTURE_RECTANGLE_ANGLE;
            attrib(dpy, config, EGL_BIND_TO_TEXTURE_TARGET_ANGLE, &mut egl_target);
            let target = if egl_target == EGL_TEXTURE_2D { gl::TEXTURE_2D } else { GL_TEXTURE_RECTANGLE_ANGLE };
            let pbuffer_attrs = [
                EGL_WIDTH, width, EGL_HEIGHT, height, EGL_IOSURFACE_PLANE_ANGLE, 0, EGL_TEXTURE_TARGET, egl_target,
                EGL_TEXTURE_INTERNAL_FORMAT_ANGLE, GL_BGRA_EXT, EGL_TEXTURE_FORMAT, EGL_TEXTURE_RGBA,
                EGL_TEXTURE_TYPE_ANGLE, gl::UNSIGNED_BYTE as c_int, EGL_NONE,
            ];
            let pbuffer = create(dpy, EGL_IOSURFACE_ANGLE, surface.as_ptr(), config, pbuffer_attrs.as_ptr());
            if pbuffer.is_null() {
                surface.release();
                return Err(format!("eglCreatePbufferFromClientBuffer (IOSurface) failed (0x{:x})", ctx.egl_error()));
            }
            let g = &ctx.gl;
            let (mut tex, mut fbo) = (0, 0);
            (g.GenTextures)(1, &mut tex);
            (g.BindTexture)(target, tex);
            let mut bound = BoundSurface { surface, pbuffer, tex, fbo: 0, width, height };
            if bind(dpy, pbuffer, EGL_BACK_BUFFER) == 0 {
                let err = ctx.egl_error();
                bound.release(ctx);
                return Err(format!("eglBindTexImage (IOSurface) failed (0x{:x})", err));
            }
            (g.GenFramebuffers)(1, &mut fbo);
            bound.fbo = fbo;
            (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
            (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, target, tex, 0);
            let complete = (g.CheckFramebufferStatus)(gl::FRAMEBUFFER) == gl::FRAMEBUFFER_COMPLETE;
            (g.BindTexture)(target, 0);
            ctx.bind_default();
            if !complete {
                bound.release(ctx);
                return Err("IOSurface framebuffer incomplete".into());
            }
            Ok(bound)
        }
    }

    /// Unbinds and deletes the GL side, then gives up the surface.
    pub(crate) fn release(self, ctx: &OffscreenGlContext) {
        unsafe {
            let dpy = ctx.egl_display();
            let release_tex_image = ctx.egl_proc("eglReleaseTexImage");
            if !release_tex_image.is_null() {
                std::mem::transmute::<_, SurfaceFn>(release_tex_image)(dpy, self.pbuffer, EGL_BACK_BUFFER);
            }
            let destroy_surface = ctx.egl_proc("eglDestroySurface");
            if !destroy_surface.is_null() {
                std::mem::transmute::<_, DestroySurface>(destroy_surface)(dpy, self.pbuffer);
            }
            if self.fbo != 0 {
                (ctx.gl.DeleteFramebuffers)(1, &self.fbo);
            }
            (ctx.gl.DeleteTextures)(1, &self.tex);
        }
        self.surface.release();
    }
}
