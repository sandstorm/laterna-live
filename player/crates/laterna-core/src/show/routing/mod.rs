//! Which output shows what. A `route` is an output (a DeckLink connector, a Syphon server, an `output_window` on a `display`) and
//! what it shows; a `surface` hands one feed of an ME to several outputs, each a `section` of its picture. `restart`: what a new
//! routing, with the MEs it asks for (`me_edit`), starts again. The show's `config` is built on this, not the other way round.

pub mod display;
pub mod me_edit;
pub mod output_window;
pub mod restart;
pub mod route;
pub mod section;
pub mod surface;
