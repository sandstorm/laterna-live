//! A live show of scenes as data, the way to operate it, and the ports it is played through (ports and adapters):
//! no threads of its own, no GL calls, no files, sockets or devices. `show`: what a show is (configuration, scenes,
//! state, routes); `api`: `Command` in, `Snapshot` out, through a `SwitcherHandle`; `ports`: what the show needs from outside,
//! as traits; `testing`: a `Store` and a `ConfigStore` in memory, the log kept for a test.

pub mod api;
pub mod ports;
pub mod show;
pub mod testing;

pub use laterna_algo_frametime::FrameRate;
