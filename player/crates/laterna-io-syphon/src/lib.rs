//! Syphon (macOS): frames shared with other apps through IOSurfaces. `SyphonServer` (server.rs) is an `Output`
//! that blits each frame into a surface bound to GL (bound_surface.rs); client.rs lists servers and reads one.
//! ffi.rs is the only file that calls the shim (native/syphon_shim.m, built by build.rs) or IOSurface. Other
//! systems get an empty crate.

#![cfg(target_os = "macos")]

mod bound_surface;
mod client;
mod ffi;
mod server;

pub use client::{list, SyphonClient};
pub use server::SyphonServer;

/// Runs the run loop for `seconds` (0 = handle what is pending) so discovery notifications get through: Syphon
/// announces servers and answers discovery with distributed notifications, which need a running run loop on the
/// main thread (a window's event loop has one; headless loops call this).
pub fn pump(seconds: f64) {
    ffi::pump(seconds)
}
