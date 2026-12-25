//! The wizard that finds out how a DeckLink card is cabled (`page`), asking its questions through a callback (`Ask`):
//! which connector sends what (`identify`, with a test pattern), the video format, and what should come out (`page`),
//! switching the card's profile when needed. The README's part B shows a run.

mod card;
mod each_connector;
mod identify;
mod memory;
mod model;
mod outcome;
mod page;
mod pictogram;
mod questions;
mod report;
mod sim;
mod steps;
mod test_pattern;

pub use page::page;
pub use questions::Ask;
pub use report::print_card;
pub use test_pattern::pattern;
