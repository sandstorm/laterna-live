//! What a show is: its configuration (`config`), its scenes (`catalog`), what its parts are named by (`ids`), what it keeps between runs (`state`), the
//! banks of the grid, the routes to outputs (`output_window`: those that are windows; `restart`: which changes of them start the show again), a `section` of an ME's picture, the `surface`s that hand one feed to several outputs, how it runs (`settings`), a moment on its clock (`show_seconds`), an ME's `brightness` and `automix`, a colour on a fader (`hue`), a scene's colours connected (`color_wheel`), the colours an ME keeps (`palette`), what each scene cost (`costs`), a `timeline` of songs and clips.
//! Nothing here names `api`: the way in and out is built on the show, not the other way round.

pub mod automix;
pub mod banks;
pub mod brightness;
pub mod catalog;
pub mod color_wheel {
    pub use laterna_show_types::colour::*;
}
pub mod config;
pub mod costs;
pub use laterna_show_types::colour::hue;
pub use laterna_show_types::ids;
pub mod output_window;
pub mod palette;
pub mod restart;
pub mod route;
pub mod section;
pub mod settings;
pub use laterna_show_types::time as show_seconds;
pub mod surface;
pub mod state;
pub mod timeline;
pub mod transition_bar;
