//! OpenGL ES 3 through EGL, loaded at run time with dlopen (no build-time GL dependency): Mesa on Linux, ANGLE
//! (Metal) on macOS, bundled next to the binary.
//!
//! dl.rs opens the libraries, egl.rs makes a display and context, gl.rs holds GL's function pointers; a context
//! (context.rs) renders into its own framebuffer and shows it in windows (window.rs). turns.rs serializes GL
//! between threads for drivers that need it. picture.rs puts a finished frame onto an output's target, cut.rs a turned
//! rectangle of a picture. read.rs is the only place that reads pixels back.

#![allow(non_snake_case, clippy::too_many_arguments)]

mod consts;
mod context;
mod cut;
mod dl;
mod egl;
pub mod external;
mod gl;
pub mod pack;
mod picture;
mod read;
mod render_target;
mod saved_state;
mod turns;
mod window;

pub use consts::*;
pub use context::{OffscreenGlContext, ShareGroup};
pub use cut::{Beyond, Cut, Cutter};
pub use egl::{NativeDisplay, EGL_PLATFORM_X11_KHR};
pub(crate) use egl::egl_function;
pub use gl::Gl;
pub use picture::{Area, FixedSize, Picture, Rows};
pub use render_target::RenderTarget;
pub use turns::{let_others, serial, without_turn, GlTurn, SerialGuard, SERIALIZE, TEST_LOCK};
pub use window::WindowSurface;
