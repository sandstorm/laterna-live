//! What a show is: its configuration (`config`), its scenes (`catalog`), what it keeps between runs (`state`), the
//! banks of the grid, the routes to outputs, a `section` of an ME's picture, how it runs (`settings`), an ME's `brightness` and `automix`, a colour on a fader (`hue`), a scene's colours connected (`color_wheel`), the colours an ME keeps (`palette`), what each scene cost (`costs`), a `timeline` of songs and clips.

pub mod automix;
pub mod banks;
pub mod brightness;
pub mod catalog;
pub mod color_wheel;
pub mod config;
pub mod costs;
pub mod hue;
pub mod palette;
pub mod route;
pub mod section;
pub mod settings;
pub mod state;
pub mod timeline;
