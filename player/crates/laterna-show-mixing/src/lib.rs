//! The rules by which an ME mixes: how it is set (`settings`), what is kept of it (`on_air`), how the rest of the show meets
//! it (`api`), and how a transition, a DSK and automix go on in time (`running`). The pictures, and whether a scene is
//! loaded, are the ME's (laterna-switcher).

mod api;
mod on_air;
mod running;
mod settings;

pub use api::{DskCommand, DskView, FadeToBlack, MeCommand, OnPreview, OnProgram};
pub use on_air::{MeOnAir, OnAir};
pub use running::{Automixer, DskState, Move, Sees, Transition};
pub use settings::{Automix, BarPosition, Brightness, Gap, Take, TakeLength, TransitionRate};

/// The README's examples run as doc tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
