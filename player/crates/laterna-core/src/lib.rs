//! The centre of Laterna Live (ports and adapters): for now the mixer (`mixer`) and the port the outputs implement
//! (`output::Output`). The switcher itself (today `live/` in the binary) moves here in a later step.

pub mod mixer;
pub mod output;
