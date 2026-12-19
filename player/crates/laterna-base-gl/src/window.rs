//! A window's EGL surface, and the offscreen frame shown in it scaled to fit.

use std::ffi::{c_int, c_void};

use crate::egl::EGL_NONE;
use crate::{GLenum, GLuint, OffscreenGlContext, COLOR_BUFFER_BIT, DRAW_FRAMEBUFFER, FRAMEBUFFER, LINEAR, READ_FRAMEBUFFER};

/// A window's EGL surface. `present` scales the offscreen frame into it (letterboxed) and swaps.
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

    /// Scales the offscreen frame into the window's `w`×`h` pixels (keeping its aspect, black bars) and swaps.
    pub fn present(&self, win: &WindowSurface, w: i32, h: i32) -> Result<(), String> {
        self.present_from(win, w, h, self.fbo, self.width, self.height, None)
    }

    /// `present` from any framebuffer of `src_w`×`src_h`; makes the window's surface current first, so
    /// several windows can share the context. `interval`: sets the surface's swap interval first (0: no vsync,
    /// n: every n-th display refresh).
    pub fn present_from(&self, win: &WindowSurface, w: i32, h: i32, src: GLuint, src_w: i32, src_h: i32, interval: Option<i32>) -> Result<(), String> {
        unsafe {
            let egl = &self.egl;
            if (egl.make_current)(egl.dpy, win.surface, win.surface, egl.ctx) == 0 {
                return Err(format!("eglMakeCurrent (window) failed (0x{:x})", (egl.error)()));
            }
            if let Some(interval) = interval {
                (egl.swap_interval)(egl.dpy, interval as c_int);
            }
            let g = &self.gl;
            let scale = (w as f64 / src_w as f64).min(h as f64 / src_h as f64);
            let (dw, dh) = ((src_w as f64 * scale).round() as i32, (src_h as f64 * scale).round() as i32);
            let (dx, dy) = ((w - dw) / 2, (h - dh) / 2);
            (g.BindFramebuffer)(DRAW_FRAMEBUFFER, 0);
            (g.Viewport)(0, 0, w, h);
            (g.ClearColor)(0.0, 0.0, 0.0, 1.0);
            (g.Clear)(COLOR_BUFFER_BIT);
            (g.BindFramebuffer)(READ_FRAMEBUFFER, src);
            (g.BlitFramebuffer)(0, 0, src_w, src_h, dx, dy, dx + dw, dy + dh, COLOR_BUFFER_BIT, LINEAR as GLenum);
            (g.BindFramebuffer)(FRAMEBUFFER, self.fbo);
            if (egl.swap_buffers)(egl.dpy, win.surface) == 0 {
                return Err(format!("eglSwapBuffers failed (0x{:x})", (egl.error)()));
            }
        }
        Ok(())
    }
}
