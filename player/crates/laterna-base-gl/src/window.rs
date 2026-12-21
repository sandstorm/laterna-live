//! A window's EGL surface, and pictures shown in it scaled to fit.

use std::ffi::{c_int, c_void};

use crate::egl::EGL_NONE;
use crate::{OffscreenGlContext, Picture, Rows};

/// A window's EGL surface. `OffscreenGlContext::present` shows a picture in it.
pub struct WindowSurface {
    surface: *mut c_void,
}
// an EGL surface handle: used by one thread at a time (the one that presents into the window)
unsafe impl Send for WindowSurface {}
unsafe impl Sync for WindowSurface {}

impl OffscreenGlContext {
    /// An EGL surface for a native window (macOS: a CALayer; X11: the Window id) and makes it current.
    /// `vsync` ties swaps to the display refresh.
    pub fn create_window_surface(&self, native_window: *mut c_void, vsync: bool) -> Result<WindowSurface, String> {
        unsafe {
            let egl = &self.egl;
            let surface = (egl.create_window_surface)(egl.dpy, egl.config, native_window, [EGL_NONE].as_ptr());
            if surface.is_null() {
                return Err(format!("eglCreateWindowSurface failed (0x{:x})", (egl.error)()));
            }
            if (egl.make_current)(egl.dpy, surface, surface, egl.ctx) == 0 {
                return Err(format!("eglMakeCurrent (window) failed (0x{:x})", (egl.error)()));
            }
            (egl.swap_interval)(egl.dpy, vsync as c_int);
            Ok(WindowSurface { surface })
        }
    }

    /// A surface of `size` like a window's, without a window: for tests of what is presented to windows.
    pub fn create_offscreen_surface(&self, (width, height): (i32, i32)) -> Result<WindowSurface, String> {
        type CreatePbufferSurface = unsafe extern "C" fn(*mut c_void, *mut c_void, *const c_int) -> *mut c_void;
        const EGL_HEIGHT: c_int = 0x3056;
        const EGL_WIDTH: c_int = 0x3057;
        let egl = &self.egl;
        let surface = unsafe {
            let create: CreatePbufferSurface = std::mem::transmute(egl.function("eglCreatePbufferSurface"));
            create(egl.dpy, egl.config, [EGL_WIDTH, width, EGL_HEIGHT, height, EGL_NONE].as_ptr())
        };
        if surface.is_null() {
            return Err(format!("eglCreatePbufferSurface failed (0x{:x})", unsafe { (egl.error)() }));
        }
        Ok(WindowSurface { surface })
    }

    /// The pixel at `x`, `y` of a `create_offscreen_surface` that no other thread presents to now (RGBA).
    pub fn read_offscreen_surface(&self, surface: &WindowSurface, (x, y): (i32, i32)) -> [u8; 4] {
        let egl = &self.egl;
        unsafe {
            (egl.make_current)(egl.dpy, surface.surface, surface.surface, egl.ctx);
            (self.gl.BindFramebuffer)(crate::FRAMEBUFFER, 0);
        }
        let pixel = self.gl.read_pixels([x, y, 1, 1]);
        self.bind_default();
        self.make_current_surfaceless();
        [pixel[0], pixel[1], pixel[2], pixel[3]]
    }

    /// Shows `picture` in the window's `size` pixels (`Gl::show_picture`) and swaps; makes the window's surface current
    /// first, so several windows can share the context. `interval`: the surface's swap interval (0: no vsync, n: every
    /// n-th display refresh).
    pub fn present(&self, win: &WindowSurface, size: (i32, i32), picture: &Picture, interval: i32) -> Result<(), String> {
        unsafe {
            let egl = &self.egl;
            if (egl.make_current)(egl.dpy, win.surface, win.surface, egl.ctx) == 0 {
                return Err(format!("eglMakeCurrent (window) failed (0x{:x})", (egl.error)()));
            }
            (egl.swap_interval)(egl.dpy, interval as c_int);
            self.gl.show_picture(picture, 0, size, Rows::BottomUp);
            self.bind_default();
            if (egl.swap_buffers)(egl.dpy, win.surface) == 0 {
                return Err(format!("eglSwapBuffers failed (0x{:x})", (egl.error)()));
            }
        }
        Ok(())
    }
}
