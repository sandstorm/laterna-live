//! Syphon (macOS): frame sharing with VJ/media-server apps through IOSurfaces.
//!
//! Output: a Syphon server hands out its BGRA8 IOSurface; ANGLE wraps it as a pbuffer
//! (EGL_ANGLE_iosurface_client_buffer) bound to a GL texture, so each frame is one GPU blit from the
//! offscreen framebuffer (flipped: IOSurface rows are top-down) followed by `publish`. No pixel readback.
//! The vendored Syphon core and its C shim are compiled by build.rs (vendor/syphon, native/syphon_shim.m). Other
//! systems than macOS get an empty crate.
//!
//! Syphon announces servers and answers discovery with distributed notifications, which need a running
//! run loop on the main thread: the window loop has one; headless loops call `pump`.

#![cfg(target_os = "macos")]

use std::ffi::{c_char, c_int, c_void, CString};

use laterna_base_gl::{self as gl, GLenum, GLuint, OffscreenGlContext};
use laterna_core::output::{Output, OutputError};

extern "C" {
    fn cn_syphon_server_new(name: *const c_char) -> *mut c_void;
    fn cn_syphon_server_surface(server: *mut c_void, width: usize, height: usize) -> *mut c_void;
    fn cn_syphon_server_publish(server: *mut c_void);
    fn cn_syphon_server_has_clients(server: *mut c_void) -> c_int;
    fn cn_syphon_server_free(server: *mut c_void);
    fn cn_syphon_pump(seconds: f64);
    fn cn_syphon_list() -> *mut c_char;
    fn cn_free(p: *mut c_void);
    fn cn_syphon_client_new(name: *const c_char) -> *mut c_void;
    fn cn_syphon_client_has_new_frame(client: *mut c_void) -> c_int;
    fn cn_syphon_client_surface(client: *mut c_void) -> *mut c_void;
    fn cn_syphon_client_free(client: *mut c_void);
    fn CFRelease(p: *const c_void);
    fn IOSurfaceLock(s: *mut c_void, options: u32, seed: *mut u32) -> c_int;
    fn IOSurfaceUnlock(s: *mut c_void, options: u32, seed: *mut u32) -> c_int;
    fn IOSurfaceGetBaseAddress(s: *mut c_void) -> *mut c_void;
    fn IOSurfaceGetBytesPerRow(s: *mut c_void) -> usize;
    fn IOSurfaceGetWidth(s: *mut c_void) -> usize;
    fn IOSurfaceGetHeight(s: *mut c_void) -> usize;
}

// EGL_ANGLE_iosurface_client_buffer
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
struct BoundSurface {
    surface: *mut c_void,
    pbuffer: *mut c_void,
    tex: GLuint,
    fbo: GLuint,
    width: i32,
    height: i32,
}

impl BoundSurface {
    /// Takes ownership of `surface` (one CFRetain).
    fn new(h: &OffscreenGlContext, surface: *mut c_void) -> Result<BoundSurface, String> {
        unsafe {
            let (width, height) = (IOSurfaceGetWidth(surface) as i32, IOSurfaceGetHeight(surface) as i32);
            let dpy = h.egl_display();
            let proc = |n: &str| {
                let p = h.egl_proc(n);
                if p.is_null() { Err(format!("EGL: {} missing", n)) } else { Ok(p) }
            };
            let choose: ChooseConfig = std::mem::transmute(proc("eglChooseConfig")?);
            let attrib: GetConfigAttrib = std::mem::transmute(proc("eglGetConfigAttrib")?);
            let create: CreatePbufferFromClientBuffer = std::mem::transmute(proc("eglCreatePbufferFromClientBuffer")?);
            let bind: SurfaceFn = std::mem::transmute(proc("eglBindTexImage")?);
            // ES3, pbuffer, bindable to an RGBA texture, 8-bit RGBA
            let attrs = [0x3040, 0x40, 0x3033, 0x1, 0x303A, 1, 0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, EGL_NONE];
            let (mut config, mut n) = (std::ptr::null_mut(), 0);
            if choose(dpy, attrs.as_ptr(), &mut config, 1, &mut n) == 0 || n == 0 {
                CFRelease(surface);
                return Err("EGL: no pbuffer config that binds to RGBA textures".into());
            }
            let mut egl_target = EGL_TEXTURE_RECTANGLE_ANGLE;
            attrib(dpy, config, EGL_BIND_TO_TEXTURE_TARGET_ANGLE, &mut egl_target);
            let target = if egl_target == EGL_TEXTURE_2D { gl::TEXTURE_2D } else { GL_TEXTURE_RECTANGLE_ANGLE };
            let pattrs = [
                EGL_WIDTH, width, EGL_HEIGHT, height, EGL_IOSURFACE_PLANE_ANGLE, 0, EGL_TEXTURE_TARGET, egl_target,
                EGL_TEXTURE_INTERNAL_FORMAT_ANGLE, GL_BGRA_EXT, EGL_TEXTURE_FORMAT, EGL_TEXTURE_RGBA,
                EGL_TEXTURE_TYPE_ANGLE, gl::UNSIGNED_BYTE as c_int, EGL_NONE,
            ];
            let pbuffer = create(dpy, EGL_IOSURFACE_ANGLE, surface, config, pattrs.as_ptr());
            if pbuffer.is_null() {
                CFRelease(surface);
                return Err(format!("eglCreatePbufferFromClientBuffer (IOSurface) failed (0x{:x})", h.egl_error()));
            }
            let g = &h.gl;
            let (mut tex, mut fbo) = (0, 0);
            (g.GenTextures)(1, &mut tex);
            (g.BindTexture)(target, tex);
            let mut s = BoundSurface { surface, pbuffer, tex, fbo: 0, width, height };
            if bind(dpy, pbuffer, EGL_BACK_BUFFER) == 0 {
                let err = h.egl_error();
                s.release(h);
                return Err(format!("eglBindTexImage (IOSurface) failed (0x{:x})", err));
            }
            (g.GenFramebuffers)(1, &mut fbo);
            s.fbo = fbo;
            (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
            (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, target, tex, 0);
            let complete = (g.CheckFramebufferStatus)(gl::FRAMEBUFFER) == gl::FRAMEBUFFER_COMPLETE;
            (g.BindTexture)(target, 0);
            h.bind_default();
            if !complete {
                s.release(h);
                return Err("IOSurface framebuffer incomplete".into());
            }
            Ok(s)
        }
    }

    fn release(&mut self, h: &OffscreenGlContext) {
        unsafe {
            let dpy = h.egl_display();
            let p = h.egl_proc("eglReleaseTexImage");
            if !p.is_null() {
                std::mem::transmute::<_, SurfaceFn>(p)(dpy, self.pbuffer, EGL_BACK_BUFFER);
            }
            let p = h.egl_proc("eglDestroySurface");
            if !p.is_null() {
                std::mem::transmute::<_, DestroySurface>(p)(dpy, self.pbuffer);
            }
            if self.fbo != 0 {
                (h.gl.DeleteFramebuffers)(1, &self.fbo);
            }
            (h.gl.DeleteTextures)(1, &self.tex);
            CFRelease(self.surface);
        }
    }
}

/// Publishes every frame as a Syphon server of the given name.
pub struct SyphonServer {
    server: *mut c_void,
    bound: Option<BoundSurface>,
}

impl SyphonServer {
    pub fn new(name: &str) -> Result<SyphonServer, String> {
        let c = CString::new(name).map_err(|_| "bad Syphon server name")?;
        let server = unsafe { cn_syphon_server_new(c.as_ptr()) };
        if server.is_null() {
            return Err(format!("could not start Syphon server \"{}\"", name));
        }
        Ok(SyphonServer { server, bound: None })
    }

    pub fn has_clients(&self) -> bool {
        unsafe { cn_syphon_server_has_clients(self.server) != 0 }
    }

}

impl Output for SyphonServer {
    fn close(&mut self, h: &OffscreenGlContext) {
        if let Some(mut b) = self.bound.take() {
            b.release(h);
        }
    }

    fn present(&mut self, h: &OffscreenGlContext, src: GLuint, _index: u64) -> Result<(), OutputError> {
        // nobody watching: no copy, no wait for the GPU (a client that connects gets the next frame)
        if !self.has_clients() {
            return Ok(());
        }
        if self.bound.as_ref().is_none_or(|b| b.width != h.width || b.height != h.height) {
            self.close(h);
            let surface = unsafe { cn_syphon_server_surface(self.server, h.width as usize, h.height as usize) };
            if surface.is_null() {
                return Err(OutputError::Reopen("Syphon: could not create the IOSurface".into()));
            }
            self.bound = Some(BoundSurface::new(h, surface).map_err(OutputError::Reopen)?);
        }
        let b = self.bound.as_ref().unwrap();
        unsafe {
            let g = &h.gl;
            (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, src);
            (g.BindFramebuffer)(gl::DRAW_FRAMEBUFFER, b.fbo);
            (g.BlitFramebuffer)(0, 0, h.width, h.height, 0, h.height, h.width, 0, gl::COLOR_BUFFER_BIT, gl::NEAREST as GLenum);
            h.bind_default();
            // the blit must have landed in the IOSurface before clients are told about the frame
            (g.Finish)();
            cn_syphon_server_publish(self.server);
        }
        Ok(())
    }
}

impl Drop for SyphonServer {
    fn drop(&mut self) {
        // the GL side (if any) leaks when close() wasn't called; the context goes away with the process
        unsafe { cn_syphon_server_free(self.server) }
    }
}

/// Runs the run loop for `seconds` (0 = handle what is pending) so discovery notifications get through.
pub fn pump(seconds: f64) {
    unsafe { cn_syphon_pump(seconds) }
}

/// Servers on this machine: (app name, server name, uuid).
pub fn list() -> Vec<(String, String, String)> {
    unsafe {
        let p = cn_syphon_list();
        let s = std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned();
        cn_free(p as *mut c_void);
        s.lines()
            .filter_map(|l| {
                let mut it = l.split('\t');
                Some((it.next()?.to_string(), it.next()?.to_string(), it.next()?.to_string()))
            })
            .collect()
    }
}

/// A connection to a Syphon server ("server name" or "app name/server name"; "" = the first one).
pub struct SyphonClient {
    client: *mut c_void,
}

impl SyphonClient {
    pub fn connect(name: &str) -> Option<SyphonClient> {
        let c = CString::new(name).ok()?;
        let client = unsafe { cn_syphon_client_new(c.as_ptr()) };
        (!client.is_null()).then_some(SyphonClient { client })
    }

    pub fn has_new_frame(&self) -> bool {
        unsafe { cn_syphon_client_has_new_frame(self.client) != 0 }
    }

    /// The current frame read back on the CPU as RGBA, top row first (diagnostics; input will bind
    /// the surface as a texture instead).
    pub fn read_rgba(&self) -> Option<(u32, u32, Vec<u8>)> {
        unsafe {
            let s = cn_syphon_client_surface(self.client);
            if s.is_null() {
                return None;
            }
            let (w, h, stride) = (IOSurfaceGetWidth(s), IOSurfaceGetHeight(s), IOSurfaceGetBytesPerRow(s));
            const READ_ONLY: u32 = 1;
            IOSurfaceLock(s, READ_ONLY, std::ptr::null_mut());
            let base = IOSurfaceGetBaseAddress(s) as *const u8;
            let mut out = Vec::with_capacity(w * h * 4);
            for y in 0..h {
                let row = std::slice::from_raw_parts(base.add(y * stride), w * 4);
                out.extend(row.chunks(4).flat_map(|p| [p[2], p[1], p[0], p[3]])); // BGRA -> RGBA
            }
            IOSurfaceUnlock(s, READ_ONLY, std::ptr::null_mut());
            CFRelease(s);
            Some((w as u32, h as u32, out))
        }
    }
}

impl Drop for SyphonClient {
    fn drop(&mut self) {
        unsafe { cn_syphon_client_free(self.client) }
    }
}
