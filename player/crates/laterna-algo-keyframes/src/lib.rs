//! Keyframe animation of port values (cables' Anim / AnimKey, 28 easings, loops, the cubic spline sampled as cables
//! does) and the patch timeline clock (CABLES.Timer, time given as an argument). Ported 1:1 so animated patches
//! evaluate to the same numbers.
//!
//! A `Key` (key.rs) carries an `easing` id (easing.rs); an `Anim` (anim.rs, built from JSON in json.rs) finds the
//! two keys around a time and shapes the fraction between them. `Timer` (timer.rs) is the clock it is read at.

mod anim;
pub mod easing;
mod json;
mod key;
mod timer;

pub use anim::{Anim, Loop};
pub use key::Key;
pub use timer::Timer;
