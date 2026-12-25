//! `OffscreenGlContext`: a GL ES 3 context current on one thread, with its own offscreen framebuffer; contexts of a
//! `ShareGroup` share textures.

use std::ffi::{c_int, c_uint, c_void};

use crate::dl::cstr;
use crate::egl::{Egl, NativeDisplay};
use crate::{
    Gl, GLuint, COLOR_ATTACHMENT0, DEPTH24_STENCIL8, DEPTH_STENCIL_ATTACHMENT, FRAMEBUFFER, FRAMEBUFFER_COMPLETE,
    RENDERBUFFER, RGBA8,
};

/// A GL ES 3 context with an offscreen RGBA8 + depth framebuffer of a fixed size.
/// Patches always render into `fbo`; a window (see `WindowSurface`) shows it scaled.
pub struct OffscreenGlContext {
    pub gl: Gl,
    pub width: i32,
    pub height: i32,
    pub fbo: GLuint,
    /// the offscreen framebuffer's color and depth renderbuffers (shared objects: `destroy` deletes them)
    renderbuffers: [GLuint; 2],
    pub(crate) egl: Egl,
}

/// A context to share textures with, for contexts on other threads (`OffscreenGlContext::new_shared`).
#[derive(Clone, Copy)]
pub struct ShareGroup {
    egl: Egl,
}
// raw EGL handles: the display and config are process-wide, the context is only used as share_context
unsafe impl Send for ShareGroup {}

impl OffscreenGlContext {
    pub fn new(width: i32, height: i32) -> Result<OffscreenGlContext, String> {
        Self::create(width, height, None, false)
    }

    /// A context whose config can also draw into windows.
    pub fn for_windows(width: i32, height: i32, native: Option<NativeDisplay>) -> Result<OffscreenGlContext, String> {
        Self::create(width, height, native, true)
    }

    fn create(width: i32, height: i32, native: Option<NativeDisplay>, windows: bool) -> Result<OffscreenGlContext, String> {
        let egl = Egl::open(native, windows)?;
        Self::with_framebuffer(egl, width, height)
    }

    /// This context's share group: contexts made from it (on other threads) share textures with this one.
    pub fn share_group(&self) -> ShareGroup {
        ShareGroup { egl: self.egl }
    }

    /// A new context in `group` (same display and config), current on the calling thread, with its own
    /// offscreen framebuffer. Textures are shared with every context of the group; framebuffers, VAOs and
    /// the like are not.
    pub fn new_shared(group: &ShareGroup, width: i32, height: i32) -> Result<OffscreenGlContext, String> {
        let egl = group.egl.shared()?;
        Self::with_framebuffer(egl, width, height)
    }

    /// A new context on `group`'s display that shares nothing with it, current on the calling thread: what the driver does for it
    /// holds nobody of the group up.
    pub fn new_apart(group: &ShareGroup, width: i32, height: i32) -> Result<OffscreenGlContext, String> {
        Self::with_framebuffer(group.egl.apart()?, width, height)
    }

    /// GL's functions for the context current on this thread, and its offscreen framebuffer.
    fn with_framebuffer(egl: Egl, width: i32, height: i32) -> Result<OffscreenGlContext, String> {
        let gl = egl.load_gl()?;
        let (fbo, renderbuffers) = offscreen_fbo(&gl, width, height)?;
        Ok(OffscreenGlContext { gl, width, height, fbo, renderbuffers, egl })
    }

    /// A GL or EGL function by name (extension functions included), null when there is none.
    pub fn proc_address(&self, name: &str) -> *mut c_void {
        unsafe { (self.egl.get_proc)(cstr(name).as_ptr()) }
    }

    /// An EGL function by name (core or extension), null when missing.
    pub fn egl_proc(&self, name: &str) -> *mut c_void {
        self.egl.function(name)
    }

    pub fn egl_display(&self) -> *mut c_void {
        self.egl.dpy
    }

    pub fn egl_error(&self) -> c_int {
        unsafe { (self.egl.error)() }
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
        unsafe { (self.gl.BindFramebuffer)(FRAMEBUFFER, fbo) };
        let px = self.gl.read_pixels([0, 0, self.width, self.height]);
        // GL's rows go bottom up
        let mut flipped = vec![0u8; px.len()];
        for y in 0..h {
            flipped[y * w * 4..(y + 1) * w * 4].copy_from_slice(&px[(h - 1 - y) * w * 4..(h - y) * w * 4]);
        }
        flipped
    }

    /// Frees the offscreen framebuffer and the context (a shared one that is done: a live source). The context
    /// must be current on this thread; nothing is current afterwards.
    pub fn destroy(self) {
        unsafe {
            (self.gl.DeleteFramebuffers)(1, &self.fbo);
            (self.gl.DeleteRenderbuffers)(2, self.renderbuffers.as_ptr());
            (self.gl.Finish)();
            let egl = self.egl;
            egl.release_current();
            type DestroyContext = unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_uint;
            let destroy_context = self.egl_proc("eglDestroyContext");
            if !destroy_context.is_null() {
                std::mem::transmute::<_, DestroyContext>(destroy_context)(egl.dpy, egl.ctx);
            }
        }
    }

    /// Unbinds this thread's context (the end of a turn).
    pub fn release_current(&self) {
        self.egl.release_current();
    }

    /// Makes the context current again without a surface (after another surface was current).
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
