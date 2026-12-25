//! An ME's mixing while the show runs, in three parts that are asked once a frame: `Transition` (AUTO, the transition bar,
//! FTB), `DskState` (one DSK), `Automixer` (when to cue and take).

mod automixer;
mod dsk_state;
mod transition;

pub use automixer::{Automixer, Move, Sees};
pub use dsk_state::DskState;
pub use transition::Transition;
