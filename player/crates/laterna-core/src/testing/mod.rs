//! For tests of what uses the show's data and ports, without files, devices or an engine: a `Store` and a
//! `ConfigStore` in memory, and the log kept for reading.

mod log;
mod memory_config;
mod memory_store;

pub use self::log::{capture_log, log_lines};
pub use memory_config::{MemoryConfig, Saved};
pub use memory_store::MemoryStore;
