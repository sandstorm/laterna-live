//! The show's web server: the Web UI (Operate, for a browser or an iPad on the LAN, and Setup) and, handed in, the
//! cables editor, all behind a PIN (`pin`). The UI sends laterna-core's `Command`s as JSON (and the few requests that are none: `messages`); what it
//! shows is the last `Snapshot` as typed views (`ui_state`), serialized to JSON; both are its TypeScript types too
//! (`typescript`). `server` starts it, `routes` answers each request, `socket` is Operate's live connection.

mod address;
mod app;
mod ask;
mod http;
mod images;
pub mod messages;
mod pairing;
mod pin;
mod render_jobs;
mod routes;
mod server;
mod show_folder;
mod socket;
mod songs;
pub mod typescript;
mod ui_files;
pub mod ui_state;
mod web;

use std::path::PathBuf;

use tiny_http::Request;

pub use address::port_free;
pub use app::SIGN;
pub use pin::{persistent_pin, random_pin};
pub use render_jobs::RenderJobs;
pub use server::start;
pub use show_folder::{FoundShow, ShowFiles, ShowFolder};

/// Answers a request it knows, else hands it back.
pub type Fallback = Box<dyn Fn(Request) -> Option<Request> + Send + Sync>;

/// What the server serves, and with which PIN.
pub struct Config {
    /// host:port to listen on
    pub addr: String,
    pub pin: String,
    /// the show's folder (images, thumbnails)
    pub root: PathBuf,
    /// the cables editor (/edit, /patch/…)
    pub editor: Option<Fallback>,
    /// the DeckLink devices there are: (index, name, output modes)
    pub devices: fn() -> Vec<(String, String, Vec<String>)>,
    /// built with Syphon
    pub syphon: bool,
    /// Setup's changes are saved (there is a show.json)
    pub saves: bool,
    /// the show's folder and the others there are, for Setup
    pub folder: Box<dyn ShowFolder>,
    /// the renders Setup starts (None: there are none, as in a measuring run)
    pub renders: Option<Box<dyn RenderJobs>>,
}
