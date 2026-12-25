//! For tests without files or devices: test sources (`sources`: red, a control, a crash, a hang, their times), a show
//! of them with its state in memory and helpers to start a source and read its frame (`show`), outputs that keep
//! their frames in memory (`outputs`), a song that plays (`music`).

mod music;
mod outputs;
mod show;
mod sources;

pub use music::{playing, run};
pub use outputs::{recorded, recording_outputs, CARD_SIZE};
pub use show::{grouped_show, pair_show, pixel_if_drawn, read_pixel, spawn, test_show, timeline_show, wait_ready, TestShow};
pub use sources::{times, TestLoader, CRASH, GLOW, HEARS, PAIR, RED, STUCK_AT_3, STUCK_GO, TIMELINE, TIMES};
