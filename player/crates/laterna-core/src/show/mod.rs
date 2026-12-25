//! What a show is: its configuration (`config`), its scenes (`catalog`), what it keeps between runs (`state`), the
//! banks of the grid, which output shows what (`routing`), how it runs (`settings`), what each scene cost (`costs`).
//! What all of it is named by and measured in (ids, the show clock's seconds, control values, colours, the palette an ME keeps) is laterna-show-types.
//! `published`: how a thread gets what another one made.
//! Nothing here names `api`: the way in and out is built on the show, not the other way round.

pub mod banks;
pub mod catalog;
pub mod config;
pub mod costs;
pub mod published;
pub mod routing;
pub mod settings;
pub mod state;
