//! The renders a show makes beside playing, each by laterna-render in a process of its own, so that a scene that crashes
//! or hangs cannot touch the show:
//! - `Thumbnails`: the pictures on the PVW buttons, made while the show is quiet (`thumbnails/`);
//! - `Renders`: what Setup ("Show") starts, laterna-core's `RenderJobs`: every thumbnail anew, or how strongly each scene
//!   reacts to sound and the gain that evens it out (`audio_gains/`).
//!
//! Both read the show's `Snapshot`; a render says how far it is with `InternalCommand::RenderJob`.

mod audio_gains;
mod laterna_render;
mod renders;
mod thumbnails;

pub use renders::{Renders, StopRenders};
pub use thumbnails::Thumbnails;
