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
