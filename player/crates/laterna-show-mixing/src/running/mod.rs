//! An ME's mixing while the show runs, in three parts that are asked once a frame: `Transition` (AUTO, the transition bar,
//! FTB), `DskState` (one DSK), `MeAutomix` (when to cue and take, and what).

mod automixer;
mod dsk_state;
mod me_automix;
mod transition;

pub use dsk_state::DskState;
pub use me_automix::{MeAutomix, MeSees};
pub use transition::Transition;
