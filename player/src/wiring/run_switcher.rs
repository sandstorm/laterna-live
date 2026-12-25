//! The switcher from the command line: the show (show.json, or a folder as one ME), the controllers beside it, and
//! the shell that runs it until it quits.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use laterna_base_media::audio;
use laterna_core::ports::ConfigStore;
use laterna_show_types::ids::MeName;
use laterna_core::show::config::{Group, MeConfig, MeSpec, ShowConfig};
use laterna_core::show::routing::display::DisplayId;
use laterna_core::show::routing::output_window::{OutputWindow, WindowId};
use laterna_core::show::routing::route::{self, Route, Sink};
use laterna_core::show::settings::{AutoRestart, FullScreen, KeepAfloat, Startup, WindowMode};
use laterna_core::FrameRate;
use laterna_show_mixing::Automix;
use laterna_source::Env;
use laterna_store_folder::FolderStore;
use laterna_switcher::switcher::measure;

use crate::cli::{decklink_specs, SwitcherArgs};
use crate::process::{logger, restart};
use crate::shell;
use crate::wiring::source_loader::SourceKinds;
use crate::wiring::{controllers, decklink, output_factory, show_folder};

/// A measuring run (`laterna measure`): its settings, and the file its table goes to.
pub type Measure = (measure::Settings, Option<PathBuf>);

pub fn measure_settings(each: u64, only: Vec<String>, out: Option<PathBuf>) -> Measure {
    let only = only.into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    (measure::Settings { each, only }, out)
}

/// The switcher: the show in `dir`, or the one opened in Setup since (restart.rs); `measure`: `laterna measure`.
pub fn run(dir: PathBuf, f: &SwitcherArgs, measure: Option<Measure>) -> Result<(), String> {
    let dir = restart::show(dir);
    let config = config_store(&dir);
    restart::after(run_show(dir, config.clone(), f, measure), config.as_deref())
}

/// The MEs of <root>/show.json (`config`), or one ME over a folder.
fn run_show(root: PathBuf, config: Option<Arc<dyn ConfigStore>>, f: &SwitcherArgs, measure: Option<Measure>) -> Result<(), String> {
    let env = env(f.seed);
    if let Some(spec) = &f.audio_in {
        let _ = audio::SPEC.set(spec.clone());
    }
    let show_config = config.as_ref().map_or_else(|| folder_show(&root, f), |config| config.read())?;
    let mut controllers = controllers::Settings {
        root: root.clone(),
        web: web_address(f, measure.is_some()),
        pin: f.pin.clone().filter(|p| !p.is_empty()),
        edit: !f.no_edit,
        // (a measuring run measures, and tests have no player to render with)
        thumbnails: measure.is_none() && !cfg!(test),
        saves: config.is_some(),
        devices: decklink::devices,
        log: None,
    };
    controllers::check(&controllers)?;
    if measure.is_none() {
        crate::process::terminal::banner(&root);
    }
    controllers.log = logger::install(!cfg!(test));
    if let Some(file) = &controllers.log {
        log::info!("log: {}", file.display());
    }
    if let Some(crash) = restart::crash_before() {
        log::error!("the show crashed and was started again: {}", crash);
    }
    let catalog = show_folder::catalog(root.clone(), show_config.groups)?;
    let store = if measure.is_some() { FolderStore::for_measuring(root) } else { FolderStore::open(root) };
    let flags = ShowFlags::of(f, restart::started_again() && config.is_some());
    let frame_rate = flags.fps.or(show_config.frame_rate).unwrap_or(FrameRate::per_second(60));
    let (measure, measure_out) = measure.unzip();
    let start = shell::Start {
        switcher: laterna_switcher::switcher::Config {
            mes: show_config.mes,
            reference: f.reference.clone().or(show_config.reference),
            frame_rate,
            vsync: !f.no_vsync,
            transition_rate: f.transition_rate,
            automix: f.automix.map(|gap| Automix { gap, take: f.automix_take }),
            startup: flags.startup,
            editor_reload: f.editor_reload,
            multiview: show_config.multiview,
            surfaces: show_config.surfaces,
            auto_restart_all: AutoRestart(f.auto_restart),
            window_mode: window_mode(f),
            measure,
        },
        catalog,
        store: Arc::new(store),
        sources: Arc::new(SourceKinds::new(env)),
        controllers: Box::new(move |switcher| controllers::start(controllers, switcher)),
    };
    let output_settings = output_factory::OutputSettings {
        #[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
        card_frames: f.decklink_frames,
    };
    let options = shell::Options {
        outputs: std::sync::Arc::new(move |routes: &[laterna_core::show::routing::route::Route]| output_factory::open(routes, output_settings)),
        config: config.clone(),
        #[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
        wizard: Some(decklink::wizard),
        #[cfg(not(all(any(target_os = "macos", target_os = "linux"), feature = "decklink")))]
        wizard: None,
        keep_display_mode: show_config.keep_display_mode,
        vsync: !f.no_vsync,
        screenshots: f.screenshots.clone(),
        seconds: f.seconds,
        window_mode: window_mode(f),
        frame_rate,
        measure_out: measure_out.flatten(),
    };
    shell::run(options, start)
}

/// The command line's settings that show.json has too. They count at the first start; a start again (after an Apply
/// in Setup) takes show.json's, else the flag would undo the frame rate just applied or start black every time.
struct ShowFlags {
    fps: Option<FrameRate>,
    startup: Startup,
}

impl ShowFlags {
    fn of(f: &SwitcherArgs, started_again_with_show_json: bool) -> ShowFlags {
        if started_again_with_show_json {
            return ShowFlags { fps: None, startup: Startup::LastOnAir };
        }
        ShowFlags { fps: f.fps, startup: if f.fresh { Startup::Fresh } else { Startup::LastOnAir } }
    }
}

fn window_mode(f: &SwitcherArgs) -> WindowMode {
    if f.headless {
        WindowMode::Headless
    } else {
        WindowMode::Windows
    }
}

/// How the show's sources run: live, Math.random seeded by --seed, else from the clock (a browser's Math.random
/// differs on every load).
fn env(seed: Option<u32>) -> Env {
    let from_clock = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u32);
    Env::live(seed.unwrap_or_else(from_clock))
}

/// The show's configuration (None: a folder without show.json, one subfolder per patch, is one ME).
fn config_store(dir: &Path) -> Option<Arc<dyn ConfigStore>> {
    laterna_store_folder::config_file(dir)?;
    Some(Arc::new(laterna_store_folder::ShowJson::new(dir)))
}

/// A folder of patches as a show of one ME, set up by the output flags.
fn folder_show(folder: &Path, f: &SwitcherArgs) -> Result<ShowConfig, String> {
    let name = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "ME".into());
    let me = MeName(name.clone());
    let flags = me_flags(f);
    let mut routes = route::from_flags(&me, &flags);
    if f.fullscreen || f.output_window {
        let window = OutputWindow { display: f.display.map(DisplayId), full_screen: FullScreen(f.fullscreen), ..OutputWindow::new(WindowId(1)) };
        routes.push(Route::program(Sink::Window(window), &me));
    }
    let mut multiview = Route::floating_multiview(route::free_window(&routes));
    if let Sink::Window(window) = &mut multiview.sink {
        window.keep_afloat = KeepAfloat(!f.no_always_on_top);
    }
    let group = Group { name, folder: folder.to_path_buf(), auto_restart: None };
    let me = MeSpec { name: me, config: MeConfig::from_flags(&flags)?, routes };
    Ok(ShowConfig { mes: vec![me], groups: vec![group], frame_rate: None, reference: None, multiview: vec![multiview], surfaces: vec![], keep_display_mode: false })
}

/// A folder ME's settings and outputs as show.json writes them (read by MeConfig::from_flags and route::from_flags).
fn me_flags(f: &SwitcherArgs) -> HashMap<String, String> {
    let mut flags = HashMap::new();
    let mut put = |key: &str, value: Option<String>| {
        if let Some(value) = value {
            flags.insert(key.to_string(), value);
        }
    };
    put("width", f.width.map(|v| v.to_string()));
    put("height", f.height.map(|v| v.to_string()));
    put("frameRate", f.fps.map(|v| v.to_string()));
    put("dsks", f.dsks.map(|v| v.to_string()));
    put("syphon", f.syphon.clone());
    put("decklink", (!f.decklink.is_empty()).then(|| decklink_specs(&f.decklink).join(",")));
    flags
}

/// Where the Web UI listens on the LAN: --web <port or host:port>, --no-web; a measuring run only with --web.
fn web_address(f: &SwitcherArgs, measuring: bool) -> Option<String> {
    match f.web.as_deref() {
        _ if f.no_web => None,
        None if measuring => None,
        None | Some("" | "true") => Some("0.0.0.0:8600".to_string()),
        Some(address) if address.contains(':') => Some(address.to_string()),
        Some(port) => Some(format!("0.0.0.0:{}", port)),
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;
    use crate::cli::Cli;

    /// --fps and --fresh hold for the first start; one after an Apply keeps show.json's frame rate and what was on air.
    #[test]
    fn flags_count_at_the_first_start_only() {
        let cli = Cli::try_parse_from(["laterna", "show", "--fps", "25", "--fresh"]).unwrap();
        let first = ShowFlags::of(&cli.switcher, false);
        assert_eq!((first.fps, first.startup), (Some(FrameRate::per_second(25)), Startup::Fresh));
        let again = ShowFlags::of(&cli.switcher, true);
        assert_eq!((again.fps, again.startup), (None, Startup::LastOnAir));
    }
}
