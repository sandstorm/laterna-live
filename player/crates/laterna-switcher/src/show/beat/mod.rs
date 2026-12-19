//! Beat and sound for the patches' values: the show's one tempo and its levels (`Beat`), and what a value that
//! follows them is at a moment (`follow_value`).

mod beat;
mod follow;

pub use beat::{Beat, Now, Settings};
pub use follow::{chance, follow_value};
