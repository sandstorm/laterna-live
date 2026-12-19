//! The engine that plays a `laterna_core` show: the show clock, a thread per scene's source, a thread per ME that
//! mixes, keys and sends its feeds to outputs, and one thread that carries out every `Command` and publishes the
//! `Snapshot`.
//!
//! - `switcher`: `Switcher::start(Config, Show, Ports)`, the command thread, routing, the DeckLink wizard's run,
//!   measuring, the watchdog;
//! - `show`: the show while it runs (`Show`: catalog, state, sources, costs, `controls`, `beat`);
//! - `clock`: the show clock; `me`: one thread per ME; `source`: a scene's source on its thread, its frame ring;
//! - `render`: the mixer, the multiview, GPU timers, the test picture; `timing`: stage times and costs;
//! - `testing`: test sources (`TestLoader`), a show of them, recording outputs.

pub mod clock;
pub mod me;
pub mod render;
pub mod show;
pub mod source;
pub mod switcher;
pub mod testing;
pub mod timing;
