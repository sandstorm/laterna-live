//! What every part of a show names things by and measures them in: values, no rules, no state. `ids`: a scene, an ME, a DSK,
//! a bank, a preset slot, a control; `time`: a moment on the show clock; `controls`: a control's values, what moves them,
//! presets; `colour`: a scene's colours connected; `hue`: a colour on a fader; `palette`: the colours an ME keeps from scene to scene;
//! `sound`: the outputs and files a song names; `chance`: random numbers that are the same wherever they are drawn.

pub mod chance;
pub mod colour;
pub mod controls;
pub mod hue;
pub mod ids;
pub mod palette;
pub mod sound;
pub mod time;

/// The README's examples run as doc tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
