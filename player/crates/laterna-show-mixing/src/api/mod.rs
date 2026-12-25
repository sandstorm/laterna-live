//! How the rest of the show meets an ME's mixing: `MeCommand` and `DskCommand` in; the scenes on it (`OnProgram`,
//! `OnPreview`), its `FadeToBlack` and each `DskView` out.

mod command;
mod view;

pub use command::{DskCommand, MeCommand};
pub use view::{DskView, FadeToBlack, OnPreview, OnProgram};
