#![allow(dead_code)] // parts of the CGL port are not used by the current op set yet
//! laterna (Laterna Live): live video and shader player; runs cables patches, ISF and Shadertoy shaders without a
//! browser or JavaScript engine. `laterna --help` lists the commands; renders for conformance, thumbnails and stills
//! are made by the laterna-render binary (player/dev/laterna-render), diagnostics are cargo examples (examples/).

#[cfg(feature = "live")]
mod shell;
#[cfg(feature = "live")]
mod surfaces;
#[cfg(feature = "live")]
mod logger;
#[cfg(feature = "live")]
mod restart;
#[cfg(feature = "live")]
mod thumbnails;
mod png_sequence;
mod content_kinds;
#[cfg(feature = "live")]
mod beat_listener;
#[cfg(feature = "live")]
mod content_loader;
#[cfg(feature = "live")]
mod show_folder;

use laterna_core::output::{Output, OutputError};
#[cfg(feature = "live")]
use laterna_core::store::ConfigStore;
mod stop;
mod window;
mod display;
mod paths;

use laterna_content_cables::engine;
use laterna_base_media::audio;

use clap::{Args, Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "laterna", version, args_conflicts_with_subcommands = true)]
#[command(about = "Laterna Live: the live switcher for cables patches, ISF and Shadertoy shaders (ATEM-style PVW / PGM, CUT, AUTO, FTB; web control page + multiview window)")]
#[command(after_help = "Put the show folder first: `laterna shows/x --web 8600`. Renders: laterna-render.")]
struct Cli {
    /// the show: a folder with show.json (its MEs and outputs), or a folder with one subfolder per patch (one ME)
    show: Option<PathBuf>,
    #[command(flatten)]
    switcher: SwitcherArgs,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Every patch of a show on air in turn (on the show's real outputs), then a table, the worst first
    Measure(MeasureArgs),
    /// What is connected: DeckLink devices and their modes, Syphon servers, audio inputs
    Devices(DevicesArgs),
    /// The switcher with the older flags (--folder <dir> | --show <dir>, --measure): `laterna <show>` replaces it
    #[command(hide = true)]
    Live(LiveArgs),
}

/// The switcher's settings. Output flags (--width … --decklink) apply to a folder without show.json (show.json has
/// them per ME).
#[derive(Args)]
struct SwitcherArgs {
    /// the control page on [host:]port (default 0.0.0.0:8600)
    #[arg(long, value_name = "[HOST:]PORT", num_args = 0..=1, default_missing_value = "")]
    web: Option<String>,
    /// the old name of --web
    #[arg(long, hide = true, num_args = 0..=1, default_missing_value = "")]
    edit: Option<String>,
    /// no control page (and no editor)
    #[arg(long)]
    no_web: bool,
    /// the control page's PIN, remembered for later starts (default: the remembered one, or a random one)
    #[arg(long)]
    pin: Option<String>,
    /// no editor links on the page
    #[arg(long)]
    no_edit: bool,
    /// the editor may not change the patch on air
    #[arg(long)]
    no_edit_pgm: bool,
    /// the multiview window as a normal window (default: above other windows; T toggles)
    #[arg(long)]
    no_on_top: bool,
    /// do not put back what was on air when the show last ran
    #[arg(long)]
    no_restore: bool,
    /// AUTO / FTB duration in seconds
    #[arg(long, default_value_t = 1.0)]
    rate: f64,
    /// cued patches hold their first frame and start when taken
    #[arg(long)]
    restart_at_take: bool,
    /// what drives the show clock: internal, or an ME's name
    #[arg(long, value_name = "internal|ME")]
    clock: Option<String>,
    /// live audio input for the WebAudio ops: <device name part>[:<channels>] or default (laterna devices audio)
    #[arg(long, value_name = "SPEC")]
    audio_in: Option<String>,
    /// Math.random seed (default: from the clock, as a browser)
    #[arg(long)]
    seed: Option<u32>,
    /// open the output window at start (else O opens it)
    #[arg(long)]
    output_window: bool,
    /// the output window fullscreen
    #[arg(long)]
    fullscreen: bool,
    /// display index for the output window
    #[arg(long)]
    display: Option<usize>,
    /// render width (default 1920, or the DeckLink mode)
    #[arg(long)]
    width: Option<i32>,
    /// render height (default 1080, or the DeckLink mode)
    #[arg(long)]
    height: Option<i32>,
    /// frame rate (default 60, or show.json "fps")
    #[arg(long)]
    fps: Option<f64>,
    /// downstream key layers of the ME
    #[arg(long)]
    keys: Option<usize>,
    #[arg(long)]
    no_vsync: bool,
    /// publish the program as Syphon server (macOS; default name Laterna)
    #[arg(long, value_name = "NAME", num_args = 0..=1, default_missing_value = "")]
    syphon: Option<String>,
    /// <device>:<mode>[:fill|key|fillkey|internal][:psf], repeatable or separated by commas (laterna devices decklink)
    #[arg(long, value_name = "SPEC")]
    decklink: Vec<String>,
    /// test: automix on (it runs itself); with a script ('0.5:snap 1:space 3:3', seconds:key) that script
    #[arg(long, hide = true, value_name = "SCRIPT", num_args = 0..=1, default_missing_value = "")]
    demo: Option<String>,
    /// test: where snap (script) / P (key) writes the multiview PNG
    #[arg(long, hide = true)]
    snap: Option<PathBuf>,
    /// test: quit after this long
    #[arg(long, hide = true)]
    seconds: Option<f64>,
    /// test: no windows
    #[arg(long, hide = true)]
    no_window: bool,
}

#[derive(Args)]
struct MeasureArgs {
    /// the show (a folder with show.json, or one subfolder per patch)
    show: PathBuf,
    /// seconds each patch is measured (plus about 2 to load and settle)
    #[arg(long, default_value_t = 3, value_parser = clap::value_parser!(u64).range(1..))]
    each: u64,
    /// only patches whose name contains one of these (separated by commas)
    #[arg(long, value_delimiter = ',')]
    only: Vec<String>,
    /// the table goes to this file too
    #[arg(long)]
    out: Option<PathBuf>,
    #[command(flatten)]
    switcher: SwitcherArgs,
}

#[derive(Args)]
struct LiveArgs {
    /// one ME over this folder (one subfolder per patch)
    #[arg(long, conflicts_with = "show")]
    folder: Option<PathBuf>,
    /// the MEs of <dir>/show.json (a folder without show.json is --folder)
    #[arg(long)]
    show: Option<PathBuf>,
    /// = laterna measure: seconds each (default 3)
    #[arg(long, num_args = 0..=1, default_missing_value = "3", value_parser = clap::value_parser!(u64).range(1..))]
    measure: Option<u64>,
    #[arg(long, value_delimiter = ',')]
    measure_only: Vec<String>,
    #[arg(long)]
    measure_out: Option<PathBuf>,
    #[command(flatten)]
    switcher: SwitcherArgs,
}

#[derive(Args)]
struct DevicesArgs {
    /// only this kind
    #[arg(value_enum)]
    kind: Option<DeviceKind>,
    /// DeckLink only, for shell completion of --decklink: one "<device>:<mode>" per line (nothing without driver)
    #[arg(long)]
    specs: bool,
}

#[derive(Clone, Copy, PartialEq, ValueEnum)]
enum DeviceKind {
    Decklink,
    Syphon,
    Audio,
}

/// Where the switcher's MEs come from.
enum ShowDir {
    /// show.json in it, else one ME over its subfolders
    Show(PathBuf),
    /// one ME over its subfolders
    Folder(PathBuf),
}

fn main() {
    let cli = Cli::parse();
    let result = match cli.command {
        Some(Command::Measure(m)) => {
            let settings = measure_settings(m.each, m.only, m.out);
            switcher(ShowDir::Show(m.show), &m.switcher, Some(settings))
        }
        Some(Command::Devices(d)) => devices(&d),
        Some(Command::Live(l)) => match (l.show, l.folder) {
            (Some(d), _) => switcher(ShowDir::Show(d), &l.switcher, l.measure.map(|each| measure_settings(each, l.measure_only, l.measure_out))),
            (None, Some(d)) => switcher(ShowDir::Folder(d), &l.switcher, l.measure.map(|each| measure_settings(each, l.measure_only, l.measure_out))),
            (None, None) => Err("live: --folder <dir> (one ME) or --show <dir> (show.json); or: laterna <show dir>".into()),
        },
        None => match cli.show {
            Some(d) => switcher(ShowDir::Show(d), &cli.switcher, None),
            None => {
                use clap::CommandFactory;
                let _ = Cli::command().print_help();
                std::process::exit(2);
            }
        },
    };
    if let Err(e) = result {
        eprintln!("error: {}", e);
        std::process::exit(1);
    }
}

/// A measuring run: its settings, and the file its table goes to.
type Measure = (laterna_core::switcher::measure::Settings, Option<PathBuf>);

fn measure_settings(each: u64, only: Vec<String>, out: Option<PathBuf>) -> Measure {
    (laterna_core::switcher::measure::Settings { each, only: only.into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect() }, out)
}

/// Math.random seed: --seed, else the clock (a browser's Math.random differs on every load).
fn seed_random(seed: Option<u32>) {
    let seed = seed.unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u32));
    engine::RANDOM_SEED.store(seed, std::sync::atomic::Ordering::Relaxed);
}

/// --decklink specs: repeated, or separated by commas.
fn decklink_specs(v: &[String]) -> Vec<&str> {
    v.iter().flat_map(|s| s.split(',')).map(|s| s.trim()).filter(|s| !s.is_empty()).collect()
}

/// The switcher: the MEs of <dir>/show.json, or one ME over a folder; `measure`: `laterna measure`.
#[cfg_attr(not(feature = "live"), allow(unused_variables))]
fn switcher(dir: ShowDir, f: &SwitcherArgs, measure: Option<Measure>) -> Result<(), String> {
    #[cfg(feature = "live")]
    {
        seed_random(f.seed);
        audio::LIVE.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(spec) = &f.audio_in {
            let _ = audio::SPEC.set(spec.clone());
        }
        // a show folder without show.json (one subfolder per patch) is one ME
        let dir = match dir {
            ShowDir::Show(d) if !d.join("show.json").exists() => ShowDir::Folder(d),
            d => d,
        };
        let config: Option<std::sync::Arc<dyn ConfigStore>> = match &dir {
            ShowDir::Show(d) => Some(std::sync::Arc::new(laterna_store_folder::ShowJson::new(d))),
            ShowDir::Folder(_) => None,
        };
        let (root, sh) = match dir {
            ShowDir::Show(root) => {
                let sh = config.as_ref().expect("a show folder has show.json").read()?;
                (root, sh)
            }
            ShowDir::Folder(folder) => {
                let window = (f.fullscreen || f.output_window).then_some((f.display, f.fullscreen));
                let name = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "ME".into());
                let flags = me_flags(f);
                let routes = laterna_core::route::from_flags(&name, &flags);
                let group = laterna_core::show_config::Group { name: name.clone(), folder: folder.clone(), restart: None };
                let me = laterna_core::me::MeSpec { name, folder: Some(folder.clone()), config: laterna_core::me::MeConfig::from_flags(&flags)?, routes, window };
                (folder, laterna_core::show_config::ShowConfig { mes: vec![me], groups: vec![group], fps: None, clock: None, on_top: None, keep_display_mode: false })
            }
        };
        // the web page listens on the LAN: --web <port or host:port>, --no-web; `measure` only with --web
        let web = match f.web.as_deref().or(f.edit.as_deref()) {
            _ if f.no_web => None,
            None if measure.is_some() => None,
            None | Some("" | "true") => Some("0.0.0.0:8600".to_string()),
            Some(a) if a.contains(':') => Some(a.to_string()),
            Some(p) => Some(format!("0.0.0.0:{}", p)),
        };
        let surfaces = surfaces::Settings {
            root: root.clone(),
            web,
            pin: f.pin.clone().filter(|p| !p.is_empty()),
            edit: !f.no_edit,
            // (a measuring run measures, and tests have no player to render with)
            thumbnails: measure.is_none() && !cfg!(test),
            saves: config.is_some(),
            devices: decklink_devices,
        };
        surfaces::check(&surfaces)?;
        if let Some(f) = logger::install(!cfg!(test)) {
            log::info!("log: {}", f.display());
        }
        let legacy: Vec<(String, PathBuf)> = sh.mes.iter().filter_map(|s| Some((s.name.clone(), s.folder.clone()?))).collect();
        let show = show_folder::open(root, sh.groups, f.restart_at_take, &legacy)?;
        let fps = f.fps.or(sh.fps).unwrap_or(60.0);
        let (measure, measure_out) = measure.unzip();
        let (automix, script) = match f.demo.as_deref() {
            None => (false, vec![]),
            // --demo: automix on every ME
            Some("" | "true") => (true, vec![]),
            Some(script) => (false, shell::parse_script(script)?),
        };
        let start = shell::Start {
            switcher: laterna_core::switcher::Config {
                mes: sh.mes,
                clock: f.clock.clone().or(sh.clock),
                fps,
                vsync: !f.no_vsync,
                rate: f.rate,
                automix,
                restore: !f.no_restore,
                reload_on_air: !f.no_edit_pgm,
                on_top: !f.no_on_top && sh.on_top.unwrap_or(true),
                multiview: !f.no_window,
                measure,
            },
            show: show.clone(),
            surfaces: Box::new(move |switcher| surfaces::start(surfaces, &show, switcher)),
        };
        let opts = shell::Options {
            outputs: std::sync::Arc::new(me_outputs),
            config: config.clone(),
            #[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
            wizard: Some(decklink_wizard),
            #[cfg(not(all(any(target_os = "macos", target_os = "linux"), feature = "decklink")))]
            wizard: None,
            keep_display_mode: sh.keep_display_mode,
            vsync: !f.no_vsync,
            script,
            snap_dir: f.snap.clone(),
            seconds: f.seconds,
            no_window: f.no_window,
            fps,
            measure_out: measure_out.flatten(),
        };
        restart::after(shell::run(opts, start), config.as_deref())
    }
    #[cfg(not(feature = "live"))]
    {
        Err("the switcher: built without the \"live\" feature".into())
    }
}

/// A folder ME's settings and outputs as show.json writes them (read by MeConfig::from_flags and route::from_flags).
#[cfg(feature = "live")]
fn me_flags(f: &SwitcherArgs) -> std::collections::HashMap<String, String> {
    let mut m = std::collections::HashMap::new();
    let mut put = |k: &str, v: Option<String>| {
        if let Some(v) = v {
            m.insert(k.to_string(), v);
        }
    };
    put("width", f.width.map(|v| v.to_string()));
    put("height", f.height.map(|v| v.to_string()));
    put("fps", f.fps.map(|v| v.to_string()));
    put("keys", f.keys.map(|v| v.to_string()));
    put("syphon", f.syphon.clone());
    put("decklink", (!f.decklink.is_empty()).then(|| decklink_specs(&f.decklink).join(",")));
    m
}

/// `laterna devices`: DeckLink devices and modes, Syphon servers, audio inputs; a heading per kind when all are shown.
fn devices(a: &DevicesArgs) -> Result<(), String> {
    if a.specs {
        // shell completion (mise tasks): one "<device>:<mode>" per line, nothing without driver/devices
        #[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
        if laterna_io_decklink::driver_version().is_some() {
            for s in laterna_io_decklink::specs() {
                println!("{}", s);
            }
        }
        return Ok(());
    }
    let kinds: [(DeviceKind, &str, fn() -> Result<(), String>); 3] =
        [(DeviceKind::Decklink, "DeckLink", decklink_list), (DeviceKind::Syphon, "Syphon servers", syphon_list), (DeviceKind::Audio, "Audio inputs", audio::list)];
    let mut first = true;
    for (kind, heading, list) in kinds {
        if a.kind.is_some_and(|k| k != kind) {
            continue;
        }
        if a.kind.is_none() {
            println!("{}== {} ==", if first { "" } else { "\n" }, heading);
            first = false;
        }
        if let Err(e) = list() {
            if a.kind.is_some() {
                return Err(e);
            }
            println!("{}", e);
        }
    }
    Ok(())
}

/// The outputs of a live ME's routes (no windows), in their order; the DeckLink ones open together (one playback
/// group: they start on the same frame).
#[cfg(feature = "live")]
fn me_outputs(routes: &[laterna_core::route::Route]) -> Result<Vec<Box<dyn Output>>, OutputError> {
    use laterna_core::route::Sink;
    let mut out: Vec<Option<Box<dyn Output>>> = routes.iter().map(|_| None).collect();
    #[allow(unused_variables)]
    let specs: Vec<(usize, &str)> = routes.iter().enumerate().filter_map(|(i, r)| if let Sink::DeckLink(d) = &r.sink { Some((i, d.as_str())) } else { None }).collect();
    #[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
    if !specs.is_empty() {
        let opened = laterna_io_decklink::DeckLinkOutput::open_all(&specs.iter().map(|s| s.1).collect::<Vec<_>>())?;
        for ((i, _), o) in specs.iter().zip(opened) {
            out[*i] = Some(Box::new(o));
        }
    }
    #[cfg(not(all(any(target_os = "macos", target_os = "linux"), feature = "decklink")))]
    if let Some((_, s)) = specs.first() {
        return Err(OutputError::GiveUp(format!("--decklink {}: built without the \"decklink\" feature", s)));
    }
    for (i, r) in routes.iter().enumerate() {
        match &r.sink {
            Sink::DeckLink(_) => {}
            #[allow(unused_variables)]
            Sink::Syphon(name) => {
                #[cfg(all(target_os = "macos", feature = "syphon"))]
                {
                    out[i] = Some(Box::new(laterna_io_syphon::SyphonServer::new(name)?));
                }
                #[cfg(not(all(target_os = "macos", feature = "syphon")))]
                return Err(OutputError::GiveUp(format!("syphon {}: Syphon needs macOS and the \"syphon\" feature", name)));
            }
            Sink::Png(dir, frames) => {
                std::fs::create_dir_all(dir).map_err(|e| format!("{}: {}", dir, e))?;
                out[i] = Some(Box::new(png_sequence::PngSequence { dir: dir.clone(), frames: frames.clone() }));
            }
            Sink::Window => return Err(OutputError::GiveUp("a window is not opened as an output".into())),
        }
    }
    Ok(out.into_iter().map(|o| o.expect("every route opened")).collect())
}

/// The DeckLink wizard of the Outputs page (laterna-core's switcher::setup), remembering the connectors in
/// ~/.config/laterna/decklink-connectors.json.
#[cfg(all(feature = "live", any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
fn decklink_wizard(simulate: bool, ask: &mut dyn FnMut(serde_json::Value) -> Result<serde_json::Value, String>) -> Result<serde_json::Value, String> {
    laterna_io_decklink::wizard::page(simulate, paths::config_file("decklink-connectors.json").as_deref(), ask)
}

/// The DeckLink devices (index, name, output modes) for live's Outputs page; none without the driver.
#[cfg(feature = "live")]
fn decklink_devices() -> Vec<(String, String, Vec<String>)> {
    #[allow(unused_mut)]
    let mut out: Vec<(String, String, Vec<String>)> = vec![];
    #[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
    if laterna_io_decklink::driver_version().is_some() {
        for line in laterna_io_decklink::list().lines() {
            match line.split_once(": ").filter(|_| !line.starts_with(' ')) {
                Some((i, name)) => out.push((i.to_string(), name.trim().to_string(), vec![])),
                None => {
                    if let (Some(d), Some(mode)) = (out.last_mut(), line.split_whitespace().next()) {
                        d.2.push(mode.to_string());
                    }
                }
            }
        }
    }
    out
}

#[cfg(all(target_os = "macos", feature = "syphon"))]
fn syphon_list() -> Result<(), String> {
    laterna_io_syphon::pump(1.0); // discovery answers arrive as notifications
    for (app, name, uuid) in laterna_io_syphon::list() {
        println!("{}\t{}\t{}", app, name, uuid);
    }
    Ok(())
}

#[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
fn decklink_list() -> Result<(), String> {
    match laterna_io_decklink::driver_version() {
        None => Err("no DeckLink driver: install Blackmagic Desktop Video".into()),
        Some(v) => {
            println!("Desktop Video {}", v);
            print!("{}", laterna_io_decklink::list());
            laterna_io_decklink::wizard::print_card();
            Ok(())
        }
    }
}

#[cfg(not(all(any(target_os = "macos", target_os = "linux"), feature = "decklink")))]
fn decklink_list() -> Result<(), String> {
    Err("built without the \"decklink\" feature".into())
}

#[cfg(not(all(target_os = "macos", feature = "syphon")))]
fn syphon_list() -> Result<(), String> {
    Err("Syphon needs macOS and the \"syphon\" feature".into())
}

#[cfg(test)]
mod cli_tests {
    use super::*;

    fn parse(a: &str) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(std::iter::once("laterna").chain(a.split_whitespace()))
    }

    #[test]
    fn unknown_flags_are_errors() {
        assert!(parse("shows/x --fullscreen --display 1").is_ok());
        assert!(parse("play --patch p.json").is_err(), "play is gone");
        assert!(parse("shows/x --fullscren").is_err());
        assert!(parse("live --show s --web 8600 --pin 1234 --bogus").is_err());
    }

    #[test]
    fn the_show_and_its_flags() {
        let c = parse("shows/x --web 8600 --pin 1234 --decklink 0:1080p50:fill,1:1080p50:key --decklink 2:1080p50 --syphon --demo").unwrap();
        assert!(c.command.is_none());
        assert_eq!(c.show, Some(PathBuf::from("shows/x")));
        let f = &c.switcher;
        assert_eq!((f.web.as_deref(), f.pin.as_deref(), f.syphon.as_deref(), f.demo.as_deref()), (Some("8600"), Some("1234"), Some(""), Some("")));
        assert_eq!(decklink_specs(&f.decklink), vec!["0:1080p50:fill", "1:1080p50:key", "2:1080p50"]);
        // the old form stays
        let Some(Command::Live(l)) = parse("live --show s --measure --measure-only a,b --no-web").unwrap().command else { panic!() };
        assert_eq!((l.measure, l.measure_only, l.switcher.no_web), (Some(3), vec!["a".to_string(), "b".to_string()], true));
        let Some(Command::Measure(m)) = parse("measure tutorial/show --each 5 --only 16i2,16c2 --no-window").unwrap().command else { panic!() };
        assert_eq!((m.each, m.only.len(), m.switcher.no_window), (5, 2, true));
        assert!(parse("measure s --each 0").is_err());
        assert!(matches!(parse("devices decklink --specs").unwrap().command, Some(Command::Devices(DevicesArgs { kind: Some(DeviceKind::Decklink), specs: true }))));
    }
}
