//! What each pad, button and fader means for the show: `Input`s to `Command`s (input.rs), the `Snapshot` to `Led`s
//! (leds.rs). It follows the active ME and switches it. grid.rs says where everything is; view.rs reads the
//! active ME from a snapshot; state.rs is what the controller remembers between inputs.

mod grid;
mod input;
mod leds;
mod state;
mod view;
#[cfg(test)]
mod tests;

pub use grid::Half;
pub use state::ApcMemory;
