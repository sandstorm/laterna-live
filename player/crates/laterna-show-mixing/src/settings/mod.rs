//! How an ME mixes, one value type each: `TransitionRate` (how long), `BarPosition` (the transition bar), `Brightness`,
//! `Automix` (how often it takes, and how).

mod automix;
mod bar_position;
mod brightness;
mod transition_rate;

pub use automix::{Automix, Gap, Take, TakeLength};
pub use bar_position::BarPosition;
pub use brightness::Brightness;
pub use transition_rate::TransitionRate;
