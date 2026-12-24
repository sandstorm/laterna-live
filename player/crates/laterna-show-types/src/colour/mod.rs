//! Colours: one on a fader (`hue`), those of a scene connected so that its main one turns all of them (`ColorWheel`,
//! `Harmony`), and what each is for (`ColorRole`).

mod color_wheel;
pub mod hue;

pub use color_wheel::{in_hue, Color, ColorRole, ColorWheel, Harmony};
