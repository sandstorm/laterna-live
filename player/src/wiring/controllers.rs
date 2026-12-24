//! What runs beside the switcher once it does: the control page with the editor, the controller, the Speed Editor, the sound input, the songs,
//! the thumbnails, the renders Setup starts. Each is stopped (and joined) when its guard is dropped, in the reverse order of their start.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use laterna_base_media::audio::SystemSpeakers;
use laterna_control_apc as apc;
use laterna_control_speed_editor as speed_editor;
use laterna_control_web as web;
use laterna_switcher::show::Show;
use laterna_switcher::switcher::Switcher;

use laterna_control_renders::{Renders, Thumbnails};
use crate::wiring::setup_folder::SetupFolder;

/// Guards of what runs, dropped in reverse order.
#[derive(Default)]
pub struct Workers(Vec<Box<dyn std::any::Any>>);

impl Workers {
    pub fn start<T: 'static>(&mut self, guard: T) {
        self.0.push(Box::new(guard));
    }
}

impl Drop for Workers {
    fn drop(&mut self) {
        while let Some(w) = self.0.pop() {
            drop(w);
        }
    }
}

pub struct Controllers {
    pub workers: Workers,
    /// The Web UI on this machine (the E key opens the editor there). `None` when the Web UI is off.
    pub web_ui: Option<WebUiAddress>,
}

/// The Web UI's address on this machine.
#[derive(Clone)]
pub struct WebUiAddress {
    /// `http://127.0.0.1:<port>`
    pub url: String,
    /// the PIN every request carries
    pub pin: String,
}

impl WebUiAddress {
    /// Opens the page `path` ("/", "/edit/…") in the browser of this machine.
    pub fn open(&self, path: &str) {
        let url = format!("{}{}?pin={}", self.url, path.replace(' ', "%20"), self.pin);
        let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        match std::process::Command::new(opener).arg(&url).spawn() {
            Ok(_) => log::info!("opened in the browser: {}", url),
            Err(e) => log::warn!("{} {}: {}", opener, url, e),
        }
    }
}

pub struct Settings {
    /// the show's folder: the editor's root, images, thumbnails
    pub root: PathBuf,
    /// the web page on this address; None: off
    pub web: Option<String>,
    /// --pin (remembered); else the remembered one, or a random one the first time
    pub pin: Option<String>,
    /// the editor in the web page
    pub edit: bool,
    /// thumbnails are made, and Setup can start renders (not in a measuring run)
    pub thumbnails: bool,
    /// Setup's changes are saved (there is a show.json)
    pub saves: bool,
    /// the DeckLink devices there are: (index, name, output modes), for Setup
    pub devices: fn() -> Vec<(String, String, Vec<String>)>,
    /// this run's log file, for Setup
    pub log: Option<PathBuf>,
}

/// Fails if another show still has the web page's port.
pub fn check(s: &Settings) -> Result<(), String> {
    s.web.as_ref().map_or(Ok(()), |addr| web::port_free(addr, Duration::from_secs(8)))
}

/// Starts them for `switcher` (of `show`).
pub fn start(s: Settings, show: &Show, switcher: &Switcher) -> Controllers {
    let mut workers = Workers::default();
    workers.start(crate::wiring::beat_listener::listen(show.beat.clone()));
    workers.start(laterna_switcher::sound::start(show.for_sound(), Arc::new(SystemSpeakers)));
    workers.start(apc::start(switcher.handle()));
    workers.start(speed_editor::start(switcher.handle()));
    let Some(addr) = s.web else { return Controllers { workers, web_ui: None } };
    let editor: Option<web::Fallback> = if s.edit {
        let native = laterna_source_cables::ops::registry().keys().map(|k| k.to_string()).collect();
        match laterna_control_editor::Backend::new(&s.root, native, crate::process::paths::config_file("editor-settings.json"), switcher.handle()) {
            Ok(b) => Some(Box::new(move |req| b.handle(req))),
            Err(e) => {
                log::warn!("editor off: {}", e);
                None
            }
        }
    } else {
        None
    };
    let sizes: Vec<_> = switcher.mes().iter().map(|m| (m.name.clone(), (m.frames.width, m.frames.height))).collect();
    if s.edit && s.thumbnails {
        workers.start(Thumbnails::start(s.root.clone(), sizes.clone(), switcher.handle()));
    }
    // (none in a measuring run, as the thumbnails)
    let renders: Option<Box<dyn laterna_core::ports::RenderJobs>> = s.thumbnails.then(|| {
        let (renders, stop) = Renders::new(s.root.clone(), sizes, switcher.handle());
        workers.start(stop);
        Box::new(renders) as Box<dyn laterna_core::ports::RenderJobs>
    });
    let pin = web::persistent_pin(s.pin, crate::process::paths::config_file("switcher-pin"));
    let folder = Box::new(SetupFolder::new(&s.root, s.log));
    let config = web::Config { addr, pin: pin.clone(), root: s.root, folder, renders, editor, devices: s.devices, syphon: cfg!(all(target_os = "macos", feature = "syphon")), saves: s.saves };
    let web_ui = match web::start(config, switcher.handle()) {
        Ok((url, port)) => {
            log::info!("control: {}   (browser / iPad; the PIN is in the address)", url);
            Some(WebUiAddress { url: format!("http://127.0.0.1:{}", port), pin })
        }
        Err(e) => {
            log::warn!("web page off: {}", e);
            None
        }
    };
    Controllers { workers, web_ui }
}
