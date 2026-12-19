#![allow(dead_code)] // parts of the CGL port are not used by the current op set yet
//! laterna (Laterna Live): live video and shader player; runs cables patches, ISF and Shadertoy shaders without a
//! browser or JavaScript engine. `laterna --help` lists the commands; renders for conformance, thumbnails and stills
//! are made by the laterna-render binary (player/dev/laterna-render), diagnostics are cargo examples (examples/).

mod control;
#[cfg(feature = "live")]
mod editor;
#[cfg(feature = "live")]
mod live;
mod output;
mod pixelfont;
mod sources;
#[cfg(all(target_os = "macos", feature = "syphon"))]
mod syphon;
#[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
mod decklink;
#[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
mod decklink_setup;

use output::Output;
#[cfg(feature = "live")]
mod timing;
mod steady;
mod stop;
mod window;
mod display;
mod paths;
#[cfg(feature = "live")]
mod gpu_timer;

use laterna_cables::{engine, ops, Patch};
use laterna_core::content::Content;
use laterna_core::{audio, gl, image, mixer, pack, png};

use clap::{Args, Parser, Subcommand, ValueEnum};
use std::path::PathBuf;
use std::time::Instant;

use sources::CLOCK_BASE;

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
    /// One patch in real time: a window (F fullscreen, Esc quit), or outputs only
    Play(PlayArgs),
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

#[derive(Args)]
struct PlayArgs {
    /// patch JSON (exported from cables)
    #[arg(long)]
    patch: String,
    /// folder with the patch's files (default: next to the patch)
    #[arg(long)]
    assets: Option<String>,
    /// render width (default 1920, or the DeckLink mode)
    #[arg(long)]
    width: Option<i32>,
    /// render height (default 1080, or the DeckLink mode)
    #[arg(long)]
    height: Option<i32>,
    /// borderless fullscreen (F toggles, Esc quits)
    #[arg(long)]
    fullscreen: bool,
    /// display index for the window / fullscreen
    #[arg(long)]
    display: Option<usize>,
    #[arg(long)]
    no_vsync: bool,
    /// reload the patch when the file changes
    #[arg(long)]
    watch: bool,
    /// live control from a browser page (bridge:serve): WebSocket on [host:]port (default 127.0.0.1:9123)
    #[arg(long, value_name = "[HOST:]PORT", num_args = 0..=1, default_missing_value = "")]
    control: Option<String>,
    /// live audio input for the WebAudio ops: <device name part>[:<channels>] or default
    #[arg(long, value_name = "SPEC")]
    audio_in: Option<String>,
    /// Math.random seed (default: from the clock, as a browser)
    #[arg(long)]
    seed: Option<u32>,
    /// publish as Syphon server (macOS; default name Laterna)
    #[arg(long, value_name = "NAME", num_args = 0..=1, default_missing_value = "")]
    syphon: Option<String>,
    /// <device>:<mode>[:fill|key|fillkey|internal][:psf], repeatable or separated by commas
    #[arg(long, value_name = "SPEC")]
    decklink: Vec<String>,
    /// outputs only (Syphon / DeckLink); DeckLink paces the patch
    #[arg(long)]
    no_window: bool,
    /// frame rate with --no-window and no DeckLink
    #[arg(long, default_value_t = 60.0)]
    fps: f64,
    /// stop after this long (with --no-window)
    #[arg(long)]
    seconds: Option<f64>,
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
        Some(Command::Play(p)) => play(&p),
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

fn measure_settings(each: u64, only: Vec<String>, out: Option<PathBuf>) -> live_measure::Settings {
    live_measure::Settings { each, only: only.into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(), out }
}

#[cfg(feature = "live")]
use live::measure as live_measure;
/// Without the switcher: what `laterna measure` would measure.
#[cfg(not(feature = "live"))]
mod live_measure {
    pub struct Settings {
        pub each: u64,
        pub only: Vec<String>,
        pub out: Option<std::path::PathBuf>,
    }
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

/// Plays one patch in real time in a window or fullscreen (window.rs), or on outputs only.
fn play(a: &PlayArgs) -> Result<(), String> {
    let path = a.patch.clone();
    seed_random(a.seed);
    audio::LIVE.store(true, std::sync::atomic::Ordering::Relaxed);
    if let Some(spec) = &a.audio_in {
        let _ = audio::SPEC.set(spec.clone());
    }
    let assets = a.assets.clone();
    stop::install();
    let outputs = play_outputs(a)?;
    if a.no_window {
        return play_headless(a, outputs);
    }
    let (width, height) = render_size(a, &outputs)?;
    let opts = window::Options {
        width,
        height,
        fullscreen: a.fullscreen,
        display: a.display,
        vsync: !a.no_vsync,
        title: format!("Laterna Live — {}", path),
        watch: a.watch.then(|| PathBuf::from(&path)),
        control: control_addr(a),
    };
    window::run(opts, outputs, Box::new(move |headless| {
        let (p, report) = Patch::load(headless, &path, assets.as_ref().map(std::path::Path::new), CLOCK_BASE)?;
        if !report.unsupported.is_empty() {
            eprintln!("warning: unsupported ops: {}", report.unsupported.join(", "));
        }
        Ok(p)
    }))
}

/// The switcher (live/): the MEs of <dir>/show.json, or one ME over a folder; `measure`: `laterna measure`.
#[cfg_attr(not(feature = "live"), allow(unused_variables))]
fn switcher(dir: ShowDir, f: &SwitcherArgs, measure: Option<live_measure::Settings>) -> Result<(), String> {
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
        let show_file = match &dir {
            ShowDir::Show(d) => Some(d.join("show.json")),
            ShowDir::Folder(_) => None,
        };
        let (root, sh) = match dir {
            ShowDir::Show(root) => {
                let sh = live::show::read(&root)?;
                (root, sh)
            }
            ShowDir::Folder(folder) => {
                let window = (f.fullscreen || f.output_window).then_some((f.display, f.fullscreen));
                let name = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "bus".into());
                let flags = me_flags(f);
                let routes = live::route::from_flags(&name, &flags);
                let group = live::pool::Group { name: name.clone(), folder: folder.clone(), restart: None };
                let me = live::bus::BusSpec { name, folder: Some(folder.clone()), config: live::bus::MeConfig::from_flags(&flags)?, routes, window };
                (folder, live::show::Show { mes: vec![me], groups: vec![group], fps: None, clock: None, on_top: None, keep_display_mode: false })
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
        let opts = live::Options {
            buses: sh.mes,
            groups: sh.groups,
            clock: f.clock.clone().or(sh.clock),
            root,
            make_outputs: bus_outputs,
            vsync: !f.no_vsync,
            rate: f.rate,
            restart_at_take: f.restart_at_take,
            // --demo: the built-in show; --demo "<script>": that script
            demo: match f.demo.as_deref() {
                None => live::Demo::Off,
                Some("" | "true") => live::Demo::Show,
                Some(script) => live::Demo::Script(live::parse_script(script)?),
            },
            snap_dir: f.snap.clone(),
            seconds: f.seconds,
            no_window: f.no_window,
            fps: f.fps.or(sh.fps).unwrap_or(60.0),
            web,
            pin: f.pin.clone().filter(|p| !p.is_empty()),
            edit: !f.no_edit,
            edit_pgm: !f.no_edit_pgm,
            on_top: !f.no_on_top && sh.on_top.unwrap_or(true),
            keep_display_mode: sh.keep_display_mode,
            restore: !f.no_restore,
            measure,
            show_file,
            devices: decklink_devices,
            #[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
            wizard: Some(decklink_setup::page),
            #[cfg(not(all(any(target_os = "macos", target_os = "linux"), feature = "decklink")))]
            wizard: None,
        };
        let file = opts.show_file.clone();
        live::mes::after(live::run(opts), file.as_deref())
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
        if decklink::driver_version().is_some() {
            for s in decklink::specs() {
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

/// --control [host:port]: live control from a browser (bridge/native-bridge.js); a bare flag = 127.0.0.1:9123
fn control_addr(a: &PlayArgs) -> Option<String> {
    let c = a.control.as_deref()?;
    Some(if c.is_empty() || c == "true" { "127.0.0.1:9123".to_string() } else if c.contains(':') { c.to_string() } else { format!("127.0.0.1:{}", c) })
}

/// The outputs `play` feeds besides its window: --syphon <name>, --decklink <spec> (repeatable).
fn play_outputs(a: &PlayArgs) -> Result<Vec<Box<dyn Output>>, String> {
    #[allow(unused_mut)] // only pushed to with the syphon / decklink features
    let mut outputs: Vec<Box<dyn Output>> = vec![];
    let specs = decklink_specs(&a.decklink);
    #[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
    for o in decklink::DeckLinkOutput::open_all(&specs)? {
        outputs.push(Box::new(o));
    }
    #[cfg(not(all(any(target_os = "macos", target_os = "linux"), feature = "decklink")))]
    if let Some(spec) = specs.first() {
        return Err(format!("--decklink {}: built without the \"decklink\" feature", spec));
    }
    if let Some(name) = &a.syphon {
        #[cfg(all(target_os = "macos", feature = "syphon"))]
        outputs.push(Box::new(syphon::SyphonServer::new(if name.is_empty() { "Laterna" } else { name })?));
        #[cfg(not(all(target_os = "macos", feature = "syphon")))]
        return Err(format!("--syphon {}: Syphon needs macOS and the \"syphon\" feature", name));
    }
    Ok(outputs)
}

/// The outputs of a live ME's routes (no windows), in their order; the DeckLink ones open together (one playback
/// group: they start on the same frame).
#[cfg(feature = "live")]
fn bus_outputs(routes: &[live::route::Route]) -> Result<Vec<Box<dyn Output>>, String> {
    use live::route::Sink;
    let mut out: Vec<Option<Box<dyn Output>>> = routes.iter().map(|_| None).collect();
    #[allow(unused_variables)]
    let specs: Vec<(usize, &str)> = routes.iter().enumerate().filter_map(|(i, r)| if let Sink::DeckLink(d) = &r.sink { Some((i, d.as_str())) } else { None }).collect();
    #[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
    if !specs.is_empty() {
        let opened = decklink::DeckLinkOutput::open_all(&specs.iter().map(|s| s.1).collect::<Vec<_>>())?;
        for ((i, _), o) in specs.iter().zip(opened) {
            out[*i] = Some(Box::new(o));
        }
    }
    #[cfg(not(all(any(target_os = "macos", target_os = "linux"), feature = "decklink")))]
    if let Some((_, s)) = specs.first() {
        return Err(format!("--decklink {}: built without the \"decklink\" feature", s));
    }
    for (i, r) in routes.iter().enumerate() {
        match &r.sink {
            Sink::DeckLink(_) => {}
            #[allow(unused_variables)]
            Sink::Syphon(name) => {
                #[cfg(all(target_os = "macos", feature = "syphon"))]
                {
                    out[i] = Some(Box::new(syphon::SyphonServer::new(name)?));
                }
                #[cfg(not(all(target_os = "macos", feature = "syphon")))]
                return Err(format!("syphon {}: Syphon needs macOS and the \"syphon\" feature", name));
            }
            Sink::Png(dir, frames) => {
                std::fs::create_dir_all(dir).map_err(|e| format!("{}: {}", dir, e))?;
                out[i] = Some(Box::new(output::PngSequence { dir: dir.clone(), frames: frames.clone() }));
            }
            Sink::Window => return Err("a window is not opened as an output".into()),
        }
    }
    Ok(out.into_iter().map(|o| o.expect("every route opened")).collect())
}

/// The DeckLink devices (index, name, output modes) for live's Outputs page; none without the driver.
#[cfg(feature = "live")]
fn decklink_devices() -> Vec<(String, String, Vec<String>)> {
    #[allow(unused_mut)]
    let mut out: Vec<(String, String, Vec<String>)> = vec![];
    #[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
    if decklink::driver_version().is_some() {
        for line in decklink::list().lines() {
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


/// --width/--height, or the size an output needs (a DeckLink mode), or 1920x1080.
fn render_size(a: &PlayArgs, outputs: &[Box<dyn Output>]) -> Result<(i32, i32), String> {
    let mut sizes = outputs.iter().filter_map(|o| o.size());
    let needed = sizes.next();
    if let Some(other) = sizes.find(|s| Some(*s) != needed) {
        return Err(format!("outputs need different frame sizes: {:?} and {:?}", needed.unwrap(), other));
    }
    let (dw, dh) = needed.unwrap_or((1920, 1080));
    Ok((a.width.unwrap_or(dw), a.height.unwrap_or(dh)))
}

/// `play --no-window`: real time without a window, for outputs only (Syphon, DeckLink).
/// A DeckLink output paces the loop with the card's clock (patch time = frame / mode rate); otherwise frames are
/// paced by the system clock at --fps. --seconds stops after that long.
fn play_headless(a: &PlayArgs, mut outputs: Vec<Box<dyn Output>>) -> Result<(), String> {
    let (path, assets) = (a.patch.as_str(), a.assets.as_deref());
    let (width, height) = render_size(a, &outputs)?;
    let clocked = outputs.iter().find_map(|o| o.frame_rate());
    let fps = clocked.unwrap_or(a.fps);
    let seconds = a.seconds;
    if outputs.is_empty() {
        return Err("--no-window needs an output (--syphon <name>, --decklink <device>)".into());
    }
    let headless = gl::Headless::new(width, height)?;
    eprintln!("renderer: {}", headless.gl.string(gl::RENDERER));
    let load = || Patch::load(&headless, path, assets.map(std::path::Path::new), CLOCK_BASE);
    let (mut p, report) = load()?;
    if !report.unsupported.is_empty() {
        eprintln!("warning: unsupported ops: {}", report.unsupported.join(", "));
    }
    let mut start = Instant::now();
    let mut watch = a.watch.then(|| window::Watch::new(std::path::PathBuf::from(path)));
    let control = control_addr(a).map(|a| control::Control::listen(&a, p.engine.ops.len())).transpose()?;
    let mut first = 1u64;
    let mut result = Ok(());
    for k in 1u64.. {
        if watch.as_mut().is_some_and(|w| w.changed()) {
            match load() {
                Ok((np, _)) => {
                    p = np;
                    start = Instant::now();
                    first = k;
                    eprintln!("patch reloaded");
                }
                Err(err) => eprintln!("reload failed, keeping the running patch: {}", err),
            }
        }
        // the card's clock: frame k is shown at k / rate (scheduled back to back); else the system clock
        let elapsed = if clocked.is_some() { (k - first) as f64 / fps } else { start.elapsed().as_secs_f64() };
        if seconds.is_some_and(|s| elapsed >= s) || stop::asked() {
            break;
        }
        if let Some(c) = &control {
            c.apply(&mut p.engine);
        }
        p.frame(elapsed, headless.fbo);
        if let Err(err) = output::present_all(&mut outputs, &headless, headless.fbo, k) {
            result = Err(err);
            break;
        }
        #[cfg(all(target_os = "macos", feature = "syphon"))]
        syphon::pump(0.0);
        let next = (k - first + 1) as f64 / fps;
        let now = start.elapsed().as_secs_f64();
        if clocked.is_none() && next > now {
            std::thread::sleep(std::time::Duration::from_secs_f64(next - now));
        }
    }
    for o in outputs.iter_mut() {
        o.close(&headless);
    }
    result
}

#[cfg(all(target_os = "macos", feature = "syphon"))]
fn syphon_list() -> Result<(), String> {
    syphon::pump(1.0); // discovery answers arrive as notifications
    for (app, name, uuid) in syphon::list() {
        println!("{}\t{}\t{}", app, name, uuid);
    }
    Ok(())
}

#[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
fn decklink_list() -> Result<(), String> {
    match decklink::driver_version() {
        None => Err("no DeckLink driver: install Blackmagic Desktop Video".into()),
        Some(v) => {
            println!("Desktop Video {}", v);
            print!("{}", decklink::list());
            decklink_setup::print_card();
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
        assert!(parse("play --patch p.json --fullscreen --display 1").is_ok());
        assert!(parse("play --patch p.json --fullscren").is_err());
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
