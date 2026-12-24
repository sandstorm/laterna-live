//! What a show is: its configuration (`config`), its scenes (`catalog`), what it keeps between runs (`state`), the
//! banks of the grid, the routes to outputs (`output_window`: those that are windows; `restart`: which changes of them start the show again), a `section` of an ME's picture, the `surface`s that hand one feed to several outputs, how it runs (`settings`), an ME's `brightness` and `automix`, the colours an ME keeps (`palette`), what each scene cost (`costs`).
//! What all of it is named by and measured in (ids, the show clock's seconds, control values, colours) is laterna-show-types.
//! `published`: how a thread gets what another one made.
//! Nothing here names `api`: the way in and out is built on the show, not the other way round.

pub mod automix;
pub mod banks;
pub mod brightness;
pub mod catalog;
pub mod config;
pub mod costs;
pub mod output_window;
pub mod palette;
pub mod published;
pub mod restart;
pub mod route;
pub mod section;
pub mod settings;
pub mod surface;
pub mod state;
pub mod transition_bar;
