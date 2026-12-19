//! The switcher from the command line: the show (show.json, or a folder as one ME), the surfaces beside it, and
//! the shell that runs it until it quits.

use std::path::PathBuf;

use laterna_switcher::switcher::measure;

use crate::cli::SwitcherArgs;

/// Where the switcher's MEs come from.
pub enum ShowDir {
    /// show.json in it, else one ME over its subfolders
    Show(PathBuf),
    /// one ME over its subfolders
    #[cfg_attr(not(feature = "live"), allow(dead_code))]
    Folder(PathBuf),
}

/// A measuring run (`laterna measure`): its settings, and the file its table goes to.
pub type Measure = (measure::Settings, Option<PathBuf>);

pub fn measure_settings(each: u64, only: Vec<String>, out: Option<PathBuf>) -> Measure {
    let only = only.into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    (measure::Settings { each, only }, out)
}

/// The switcher: the MEs of <dir>/show.json, or one ME over a folder; `measure`: `laterna measure`.
#[cfg(feature = "live")]
pub fn run(dir: ShowDir, f: &SwitcherArgs, measure: Option<Measure>) -> Result<(), String> {
    use laterna_base_media::audio;
    use laterna_core::Rate;

    use crate::{decklink, logger, outputs, restart, shell, show_folder, surfaces};

    let env = live::env(f.seed);
    if let Some(spec) = &f.audio_in {
        let _ = audio::SPEC.set(spec.clone());
    }
    let (root, config, show_config) = live::show_config(dir, f)?;
    let surfaces = surfaces::Settings {
        root: root.clone(),
        web: live::web_address(f, measure.is_some()),
        pin: f.pin.clone().filter(|p| !p.is_empty()),
        edit: !f.no_edit,
        // (a measuring run measures, and tests have no player to render with)
        thumbnails: measure.is_none() && !cfg!(test),
        saves: config.is_some(),
        devices: decklink::devices,
    };
    surfaces::check(&surfaces)?;
    if let Some(file) = logger::install(!cfg!(test)) {
        log::info!("log: {}", file.display());
    }
    let show = show_folder::open(root, show_config.groups, f.restart_at_take, env)?;
    let fps = f.fps.or(show_config.fps).unwrap_or(Rate::per_second(60));
    let (measure, measure_out) = measure.unzip();
    let (automix, script) = live::demo(f)?;
    let start = shell::Start {
        switcher: laterna_switcher::switcher::Config {
            mes: show_config.mes,
            clock: f.clock.clone().or(show_config.clock),
            fps,
            vsync: !f.no_vsync,
            rate: f.rate,
            automix,
            restore: !f.no_restore,
            reload_on_air: !f.no_edit_pgm,
            on_top: !f.no_on_top && show_config.on_top.unwrap_or(true),
            multiview: !f.no_window,
            measure,
        },
        show: show.clone(),
        surfaces: Box::new(move |switcher| surfaces::start(surfaces, &show, switcher)),
    };
    let options = shell::Options {
        outputs: std::sync::Arc::new(outputs::me_outputs),
        config: config.clone(),
        #[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
        wizard: Some(decklink::wizard),
        #[cfg(not(all(any(target_os = "macos", target_os = "linux"), feature = "decklink")))]
        wizard: None,
        keep_display_mode: show_config.keep_display_mode,
        vsync: !f.no_vsync,
        script,
        snap_dir: f.snap.clone(),
        seconds: f.seconds,
        no_window: f.no_window,
        fps,
        measure_out: measure_out.flatten(),
    };
    restart::after(shell::run(options, start), config.as_deref())
}

#[cfg(not(feature = "live"))]
pub fn run(_dir: ShowDir, _f: &SwitcherArgs, _measure: Option<Measure>) -> Result<(), String> {
    Err("the switcher: built without the \"live\" feature".into())
}

#[cfg(feature = "live")]
mod live {
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::Arc;

    use laterna_core::ports::ConfigStore;
    use laterna_core::show::config::{Group, MeConfig, MeSpec, ShowConfig};
    use laterna_core::show::route;
    use laterna_source::Env;

    use super::ShowDir;
    use crate::cli::{decklink_specs, SwitcherArgs};
    use crate::shell;

    /// How the show's sources run: live, Math.random seeded by --seed, else from the clock (a browser's Math.random
    /// differs on every load).
    pub(super) fn env(seed: Option<u32>) -> Env {
        let from_clock = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u32);
        Env::live(seed.unwrap_or_else(from_clock))
    }

    /// The show's folder, where its show.json is kept (none for a plain folder), and the show as configured.
    pub(super) fn show_config(dir: ShowDir, f: &SwitcherArgs) -> Result<(PathBuf, Option<Arc<dyn ConfigStore>>, ShowConfig), String> {
        // a show folder without show.json (one subfolder per patch) is one ME
        let dir = match dir {
            ShowDir::Show(d) if !d.join("show.json").exists() => ShowDir::Folder(d),
            d => d,
        };
        match dir {
            ShowDir::Show(root) => {
                let store: Arc<dyn ConfigStore> = Arc::new(laterna_store_folder::ShowJson::new(&root));
                let show_config = store.read()?;
                Ok((root, Some(store), show_config))
            }
            ShowDir::Folder(folder) => {
                let show_config = folder_show(&folder, f)?;
                Ok((folder, None, show_config))
            }
        }
    }

    /// A folder of patches as a show of one ME, set up by the output flags.
    fn folder_show(folder: &std::path::Path, f: &SwitcherArgs) -> Result<ShowConfig, String> {
        let window = (f.fullscreen || f.output_window).then_some((f.display, f.fullscreen));
        let name = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "ME".into());
        let flags = me_flags(f);
        let routes = route::from_flags(&name, &flags);
        let group = Group { name: name.clone(), folder: folder.to_path_buf(), restart: None };
        let me = MeSpec { name, config: MeConfig::from_flags(&flags)?, routes, window };
        Ok(ShowConfig { mes: vec![me], groups: vec![group], fps: None, clock: None, on_top: None, keep_display_mode: false })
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
        put("fps", f.fps.map(|v| v.to_string()));
        put("keys", f.keys.map(|v| v.to_string()));
        put("syphon", f.syphon.clone());
        put("decklink", (!f.decklink.is_empty()).then(|| decklink_specs(&f.decklink).join(",")));
        flags
    }

    /// Where the Web UI listens on the LAN: --web <port or host:port>, --no-web; a measuring run only with --web.
    pub(super) fn web_address(f: &SwitcherArgs, measuring: bool) -> Option<String> {
        match f.web.as_deref() {
            _ if f.no_web => None,
            None if measuring => None,
            None | Some("" | "true") => Some("0.0.0.0:8600".to_string()),
            Some(address) if address.contains(':') => Some(address.to_string()),
            Some(port) => Some(format!("0.0.0.0:{}", port)),
        }
    }

    /// --demo: automix on every ME, or with a script, the script's keys.
    pub(super) fn demo(f: &SwitcherArgs) -> Result<(bool, Vec<(f64, String)>), String> {
        Ok(match f.demo.as_deref() {
            None => (false, vec![]),
            Some("" | "true") => (true, vec![]),
            Some(script) => (false, shell::parse_script(script)?),
        })
    }
}
