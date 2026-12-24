//! The process the show runs in: started again after a crash (`supervisor/`, `crash_report/`) or for a change that
//! needs it (`restart`), ended in order (`stop`), what it says (`logger`, `terminal`) and where it keeps the user's
//! files (`paths`).

pub mod crash_report;
pub mod logger;
pub mod paths;
pub mod restart;
pub mod stop;
pub mod supervisor;
pub mod terminal;
