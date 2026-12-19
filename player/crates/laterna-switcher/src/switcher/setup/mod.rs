//! A DeckLink setup wizard (the `Wizard` port): its question goes into the snapshot (`WizardView`), the surfaces answer
//! with `WizardRequest`s. While it runs the card
//! is its own: every DeckLink output of the show is closed. At the end its outputs are applied, or the routing from
//! before comes back: on cancel, on an error, and when no page has shown the wizard for a while (a closed tab must
//! not keep the outputs off).

mod run;
#[cfg(test)]
mod tests;
mod wizard;

pub use wizard::{request, Setup, Wizard};
