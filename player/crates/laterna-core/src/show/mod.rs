//! What a show is: its configuration (`config`), its scenes (`catalog`), what it keeps between runs (`state`), the
//! banks of the grid, the routes to outputs, how it runs (`settings`), an ME's `brightness` and `automix`, colours a value moves along (`hue`), what each scene cost (`costs`).

pub mod automix;
pub mod banks;
pub mod brightness;
pub mod catalog;
pub mod config;
pub mod costs;
pub mod hue;
pub mod route;
pub mod settings;
pub mod state;
