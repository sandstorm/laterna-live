//! Which output shows what. A `route` is an output (a DeckLink connector: `decklink_spec`, a Syphon server, an `output_window` on a `display`) and
//! what it shows; a `surface` hands one feed of an ME to several outputs, each a `section` of its picture. `restart`: what a new
//! routing, with the MEs it asks for (`me_edit`), starts again. The show's `config` is built on this, not the other way round. All of
//! it is reached here: which file a type is in is this folder's own matter.

mod decklink_spec;
mod display;
mod me_edit;
mod output_window;
mod restart;
mod route;
mod section;
mod surface;

pub use decklink_spec::{DeckLinkDevice, DeckLinkMode, DeckLinkSignal, DeckLinkSpec, Psf};
pub use display::DisplayId;
pub use me_edit::{check_mes, DskCount, MeEdit, PictureSide, FRAME_RATES};
pub use output_window::{OutputWindow, WindowId};
pub use restart::{Drastic, Restart};
pub use route::{check_routes, describe, first_window, free_window, from_flags, Feed, OutputName, Route, RouteJson, Shown, Sink, SyphonName};
pub use section::{Angle, Section};
pub use surface::{check_surfaces, migrated, normalized, on_new_names, Surface, SurfaceId, SurfaceName};
