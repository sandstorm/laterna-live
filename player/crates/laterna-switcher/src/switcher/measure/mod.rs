//! A measuring run: every scene of the show goes on air for a moment, one after the other, and is measured under the
//! show's real conditions (its ME, outputs and window); then a table, the worst first. `run`: the run, one step per
//! round of the command loop; `table`: its rows and the report.

mod run;
mod table;

pub use run::{Measure, Next, Settings};
