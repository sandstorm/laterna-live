#![allow(dead_code)] // parts of the CGL port are not used by the current op set yet
//! laterna (Laterna Live): live video and shader player; runs cables patches, ISF and Shadertoy shaders without a browser or JavaScript engine.
//!
//! Conformance CLI (see PROTOCOL.md):
//!   laterna list-ops
//!   laterna render --patch <file> --out <dir> --width <w> --height <h> --frames <k,k,...> [--assets <dir>]
//!   laterna bench  --patch <file> --out <file.json> --width <w> --height <h> --frames <n> [--warmup <n>] [--no-draw]
//!
//! Window (real time, F = fullscreen, Esc = quit):
//!   laterna play --patch <file> [--assets <dir>] [--width 1920 --height 1080] [--fullscreen] [--display <n>] [--no-vsync]
//!                      [--syphon <server name>] [--decklink <device>[:<mode>][:fill|key|fillkey|internal]]...
//!                      [--no-window [--fps 60] [--seconds <s>]]
//!
//! DeckLink: laterna decklink-list | decklink-setup [--simulate duo2-4dhd|duo2-2dfd|none] (wizard)
//! (--decklink may also hold several specs separated by commas)
//!
//! Syphon (macOS) diagnostics:
//!   laterna syphon-list
//!   laterna syphon-grab [--server <name | app/name>] --out <file.png> [--timeout <s>]
//!
//! Live switcher (ATEM-style: PVW / PGM, CUT, AUTO, FTB; web control page + multiview window, see live/):
//!   laterna live --folder <dir with one subfolder per patch> | --show <dir with show.json>
//!                      [--rate 1.0] [--restart-at-take] [--clock internal|<ME>] [--demo [<script>]] [--snap <dir>] [--seconds <s>]
//!                      [--no-window [--fps 60]] [--web <[host:]port> | --no-web] [--pin <n>] [--no-edit] [--no-edit-pgm] [--no-on-top] [--no-restore]
//!                      [--measure [<seconds each>] [--measure-only <text,…>] [--measure-out <file>]]   (live/measure.rs)
//!                      [--output-window | --fullscreen [--display n]]  (--folder; else the output window opens with O)
//!                      [--width --height --no-vsync --syphon --decklink as for play]  (--folder; show.json per bus)
//!
//! GPU timing probe (can this GPU measure its own time? timer queries vs a fence vs glFinish; see gpu_probe.rs):
//!   laterna gpu-probe [--width 1920 --height 1080] [--patch <patch.json> [--frames 120]]
//!
//! Mixer:
//!   laterna mix --patch a.json --patch b.json --fade <start_s>:<duration_s> [--curve linear|smooth] --out <dir> --frames <spec>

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
mod gpu_probe;
mod paths;
#[cfg(feature = "live")]
mod gpu_timer;

// cables.gl in Rust (crates/cables-core), under the names the modules had before the split
use cables_core::{audio, engine, gl, image, mixer, ops, pack, png};
use cables_core::content::{Content, Patch};

use std::collections::HashMap;
use std::time::Instant;

/// The protocol clock: frame k runs at 10 s + k/60 s (the reference page starts its clock at 10 s).
const CLOCK_BASE: f64 = 10.0;
const FPS: f64 = 60.0;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let result = match args.get(1).map(|s| s.as_str()) {
        Some("list-ops") => list_ops(),
        Some("audio-list") => audio::list(),
        Some("render") => flags_of("render", &args[2..]).and_then(|f| render(&f)),
        Some("bench") => flags_of("bench", &args[2..]).and_then(|f| bench(&f)),
        Some("mix") => flags_of("mix", &args[2..]).and_then(|f| mix(&f)),
        Some("play") => flags_of("play", &args[2..]).and_then(|f| play(&f)),
        Some("live") => flags_of("live", &args[2..]).and_then(|f| live(&f)),
        Some("gpu-probe") => flags_of("gpu-probe", &args[2..]).and_then(|f| gpu_probe::run(&f)),
        Some("syphon-list") => syphon_list(),
        Some("decklink-list") => decklink_list(),
        Some("decklink-setup") => flags_of("decklink-setup", &args[2..]).and_then(|f| decklink_setup(&f)),
        // shell completion (mise tasks): one "<device>:<mode>" per line, nothing without driver/devices
        Some("decklink-specs") => {
            #[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
            if decklink::driver_version().is_some() {
                for s in decklink::specs() {
                    println!("{}", s);
                }
            }
            Ok(())
        }
        Some("syphon-grab") => flags_of("syphon-grab", &args[2..]).and_then(|f| syphon_grab(&f)),
        // diagnostic: decode an image file with the built-in decoders and write it as PNG
        Some("decode-image") => (|| {
            let (src, dst) = (args.get(2).ok_or("decode-image <in> <out.png>")?, args.get(3).ok_or("decode-image <in> <out.png>")?);
            let img = image::decode(&std::fs::read(src).map_err(|e| e.to_string())?)?;
            std::fs::write(dst, png::encode_rgba(img.width, img.height, &img.data)).map_err(|e| e.to_string())
        })(),
        _ => Err("usage: laterna list-ops | render ... | bench ... | play ... | live ... | mix ... | gpu-probe (see PROTOCOL.md)".into()),
    };
    if let Err(e) = result {
        eprintln!("error: {}", e);
        std::process::exit(1);
    }
}

/// The flags each command reads; any other is an error (a typo like --fullscren would otherwise be ignored).
const KNOWN_FLAGS: [(&str, &[&str]); 8] = [
    ("render", &["patch", "out", "width", "height", "frames", "assets", "load-frames", "no-draw", "seed", "params", "pace"]),
    ("bench", &["patch", "out", "width", "height", "frames", "warmup", "assets", "no-draw"]),
    ("mix", &["patch", "out", "width", "height", "frames", "fade", "curve", "assets", "seed"]),
    ("play", &[
        "patch", "assets", "width", "height", "fullscreen", "display", "no-vsync", "syphon", "decklink", "no-window", "fps", "seconds",
        "watch", "control", "audio-in", "seed",
    ]),
    ("live", &[
        "folder", "show", "rate", "restart-at-take", "clock", "demo", "snap", "seconds", "no-window", "fps", "web", "edit", "no-web", "pin",
        "no-edit", "no-edit-pgm", "no-on-top", "no-restore", "measure", "measure-only", "measure-out", "output-window", "fullscreen", "display", "width", "height", "keys", "no-vsync", "syphon",
        "decklink", "audio-in", "seed",
    ]),
    ("gpu-probe", &["width", "height", "patch", "frames", "assets"]),
    ("syphon-grab", &["server", "out", "timeout"]),
    ("decklink-setup", &["simulate", "mode", "goal", "yes", "test", "out"]),
];

/// `flags`, checked against the command's known flags.
fn flags_of(cmd: &str, args: &[String]) -> Result<HashMap<String, String>, String> {
    let f = flags(args);
    let known = KNOWN_FLAGS.iter().find(|k| k.0 == cmd).map(|k| k.1).unwrap_or(&[]);
    let mut unknown: Vec<&String> = f.keys().filter(|k| !known.contains(&k.as_str())).collect();
    unknown.sort();
    match unknown.first() {
        None => Ok(f),
        Some(_) => Err(format!(
            "{}: unknown flag{} {} (it takes: --{})",
            cmd,
            if unknown.len() > 1 { "s" } else { "" },
            unknown.iter().map(|k| format!("--{}", k)).collect::<Vec<_>>().join(" "),
            known.join(" --")
        )),
    }
}

fn flags(args: &[String]) -> HashMap<String, String> {
    let mut m = HashMap::new();
    let mut i = 0;
    while i < args.len() {
        if let Some(k) = args[i].strip_prefix("--") {
            match args.get(i + 1).filter(|v| !v.starts_with("--")) {
                Some(v) => {
                    // repeated flags (--patch a --patch b) are kept, separated by '\n'
                    m.entry(k.to_string()).and_modify(|old: &mut String| { old.push('\n'); old.push_str(v) }).or_insert_with(|| v.clone());
                    i += 2;
                }
                None => {
                    m.insert(k.to_string(), String::new()); // boolean flag
                    i += 1;
                }
            }
        } else {
            i += 1;
        }
    }
    m
}

fn flag<T: std::str::FromStr>(f: &HashMap<String, String>, k: &str, default: Option<T>) -> Result<T, String> {
    match f.get(k) {
        Some(v) => v.parse().map_err(|_| format!("bad value for --{}: {}", k, v)),
        None => default.ok_or(format!("missing --{}", k)),
    }
}

fn list_ops() -> Result<(), String> {
    let mut names: Vec<_> = ops::registry().keys().copied().collect();
    names.sort();
    println!("[{}]", names.iter().map(|n| format!("\"{}\"", n)).collect::<Vec<_>>().join(","));
    Ok(())
}

fn load(f: &HashMap<String, String>) -> Result<(engine::Engine, gl::Headless, engine::LoadReport), String> {
    let path: String = flag(f, "patch", None)?;
    let width: i32 = flag(f, "width", Some(640))?;
    let height: i32 = flag(f, "height", Some(360))?;
    let headless = gl::Headless::new(width, height)?;
    let (mut e, report) = load_patch(&headless, &path, f.get("assets"))?;
    e.cgl.target_fbo = headless.fbo;
    e.cgl.skip_draws = f.contains_key("no-draw");
    Ok((e, headless, report))
}

/// One patch engine on an existing GL context.
fn load_patch(headless: &gl::Headless, path: &str, assets: Option<&String>) -> Result<(engine::Engine, engine::LoadReport), String> {
    // assets resolve against --assets, or the patch file's folder
    let (p, report) = cables_core::content::Patch::load(headless, path, assets.map(std::path::Path::new), CLOCK_BASE)?;
    Ok((p.engine, report))
}

/// Plays one patch in real time in a window or fullscreen (window.rs).
/// Math.random seed: --seed, else the protocol's fixed one for renders, or the clock when `live`
/// (a browser's Math.random differs on every load).
fn seed_random(f: &HashMap<String, String>, live: bool) -> Result<(), String> {
    let seed = match f.get("seed") {
        Some(s) => s.parse::<u32>().map_err(|_| format!("--seed: not a number: {}", s))?,
        None if live => std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u32),
        None => return Ok(()),
    };
    engine::RANDOM_SEED.store(seed, std::sync::atomic::Ordering::Relaxed);
    Ok(())
}

fn play(f: &HashMap<String, String>) -> Result<(), String> {
    let path: String = flag(f, "patch", None)?;
    seed_random(f, true)?;
    audio::LIVE.store(true, std::sync::atomic::Ordering::Relaxed);
    if let Some(spec) = f.get("audio-in") {
        let _ = audio::SPEC.set(spec.clone());
    }
    let assets = f.get("assets").cloned();
    stop::install();
    let outputs = live_outputs(f)?;
    if f.contains_key("no-window") {
        return play_headless(f, &path, assets.as_ref(), outputs);
    }
    let (width, height) = render_size(f, &outputs)?;
    let opts = window::Options {
        width,
        height,
        fullscreen: f.contains_key("fullscreen"),
        display: f.get("display").map(|d| d.parse().map_err(|_| format!("bad --display: {}", d))).transpose()?,
        vsync: !f.contains_key("no-vsync"),
        title: format!("Laterna Live — {}", path),
        watch: f.contains_key("watch").then(|| std::path::PathBuf::from(&path)),
        control: control_addr(f),
    };
    window::run(opts, outputs, Box::new(move |headless| {
        let (p, report) = Patch::load(headless, &path, assets.as_ref().map(std::path::Path::new), CLOCK_BASE)?;
        if !report.unsupported.is_empty() {
            eprintln!("warning: unsupported ops: {}", report.unsupported.join(", "));
        }
        Ok(p)
    }))
}

/// `live`: the switcher (live/): one bus from --folder, or the buses of --show <dir>/show.json (without show.json:
/// one bus of <dir>, like --folder).
fn live(f: &HashMap<String, String>) -> Result<(), String> {
    #[cfg(feature = "live")]
    {
        seed_random(f, true)?;
        audio::LIVE.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(spec) = f.get("audio-in") {
            let _ = audio::SPEC.set(spec.clone());
        }
        let display = f.get("display").map(|d| d.parse().map_err(|_| format!("bad --display: {}", d))).transpose()?;
        // --show on a folder without show.json (one subfolder per patch) is --folder
        let show_is_folder = f.get("show").is_some_and(|d| !std::path::Path::new(d).join("show.json").exists());
        let (show, folder) = match (f.get("show"), f.get("folder")) {
            (Some(d), None) if show_is_folder => (None, Some(d)),
            o => o,
        };
        let (root, sh) = match (show, folder) {
            (Some(dir), None) => {
                let root = std::path::PathBuf::from(dir);
                (root.clone(), live::show::read(&root)?)
            }
            (None, Some(folder)) => {
                let folder = std::path::PathBuf::from(folder);
                let window = (f.contains_key("fullscreen") || f.contains_key("output-window")).then_some((display, f.contains_key("fullscreen")));
                let name = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "bus".into());
                let routes = live::route::from_flags(&name, f);
                let group = live::pool::Group { name: name.clone(), folder: folder.clone(), restart: None };
                let me = live::bus::BusSpec { name, folder: Some(folder.clone()), config: live::bus::MeConfig::from_flags(f)?, routes, window };
                (folder, live::show::Show { mes: vec![me], groups: vec![group], fps: None, clock: None, on_top: None, keep_display_mode: false })
            }
            _ => return Err("live: --folder <dir> (one bus) or --show <dir> (show.json)".into()),
        };
        // the web page listens on the LAN: --web <port or host:port>, --no-web (--edit is the old name)
        let web = if f.contains_key("no-web") {
            None
        } else {
            Some(match f.get("web").or(f.get("edit")).map(|s| s.as_str()) {
                None | Some("" | "true") => "0.0.0.0:8600".to_string(),
                Some(a) if a.contains(':') => a.to_string(),
                Some(p) => format!("0.0.0.0:{}", p),
            })
        };
        let opts = live::Options {
            buses: sh.mes,
            groups: sh.groups,
            clock: f.get("clock").cloned().or(sh.clock),
            root,
            make_outputs: bus_outputs,
            vsync: !f.contains_key("no-vsync"),
            rate: flag(f, "rate", Some(1.0))?,
            restart_at_take: f.contains_key("restart-at-take"),
            // --demo: the built-in show; --demo "<script>": that script
            demo: match f.get("demo").map(|s| s.as_str()) {
                None => live::Demo::Off,
                Some("" | "true") => live::Demo::Show,
                Some(script) => live::Demo::Script(live::parse_script(script)?),
            },
            snap_dir: f.get("snap").map(std::path::PathBuf::from),
            seconds: f.get("seconds").map(|s| s.parse().map_err(|_| format!("bad --seconds: {}", s))).transpose()?,
            no_window: f.contains_key("no-window"),
            fps: flag(f, "fps", Some(sh.fps.unwrap_or(60.0)))?,
            web,
            pin: f.get("pin").filter(|p| !p.is_empty()).cloned(),
            edit: !f.contains_key("no-edit"),
            edit_pgm: !f.contains_key("no-edit-pgm"),
            on_top: !f.contains_key("no-on-top") && sh.on_top.unwrap_or(true),
            keep_display_mode: sh.keep_display_mode,
            restore: !f.contains_key("no-restore"),
            measure: match f.get("measure").map(|s| s.as_str()) {
                None => None,
                Some(s) => Some(live::measure::Settings {
                    each: if s.is_empty() || s == "true" { 3 } else { s.parse().ok().filter(|n| *n > 0).ok_or(format!("--measure {}: seconds per patch", s))? },
                    only: f.get("measure-only").map(|o| o.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default(),
                    out: f.get("measure-out").map(std::path::PathBuf::from),
                }),
            },
            show_file: show.map(|d| std::path::Path::new(d).join("show.json")),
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
        let _ = f;

        Err("live: built without the \"live\" feature".into())
    }
}

/// --control [host:port]: live control from a browser (bridge/native-bridge.js); a bare flag = 127.0.0.1:9123
fn control_addr(f: &HashMap<String, String>) -> Option<String> {
    let a = f.get("control")?;
    Some(if a.is_empty() || a == "true" { "127.0.0.1:9123".to_string() } else if a.contains(':') { a.clone() } else { format!("127.0.0.1:{}", a) })
}

/// The outputs `play` feeds besides its window: --syphon <name>, --decklink <spec> (repeatable).
fn live_outputs(f: &HashMap<String, String>) -> Result<Vec<Box<dyn Output>>, String> {
    #[allow(unused_mut)] // only pushed to with the syphon / decklink features
    let mut outputs: Vec<Box<dyn Output>> = vec![];
    let specs: Vec<&str> = f.get("decklink").map(|s| s.split(['\n', ',']).map(|s| s.trim()).filter(|s| !s.is_empty()).collect()).unwrap_or_default();
    #[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
    for o in decklink::DeckLinkOutput::open_all(&specs)? {
        outputs.push(Box::new(o));
    }
    #[cfg(not(all(any(target_os = "macos", target_os = "linux"), feature = "decklink")))]
    for spec in specs {
        #[cfg(not(all(any(target_os = "macos", target_os = "linux"), feature = "decklink")))]
        return Err(format!("--decklink {}: built without the \"decklink\" feature", spec));
    }
    if let Some(name) = f.get("syphon") {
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
fn render_size(f: &HashMap<String, String>, outputs: &[Box<dyn Output>]) -> Result<(i32, i32), String> {
    let mut sizes = outputs.iter().filter_map(|o| o.size());
    let needed = sizes.next();
    if let Some(other) = sizes.find(|s| Some(*s) != needed) {
        return Err(format!("outputs need different frame sizes: {:?} and {:?}", needed.unwrap(), other));
    }
    let (dw, dh) = needed.unwrap_or((1920, 1080));
    Ok((flag(f, "width", Some(dw))?, flag(f, "height", Some(dh))?))
}

/// `play --no-window`: real time without a window, for outputs only (Syphon, DeckLink).
/// A DeckLink output paces the loop with the card's clock (patch time = frame / mode rate); otherwise frames are
/// paced by the system clock at --fps. --seconds stops after that long.
fn play_headless(f: &HashMap<String, String>, path: &str, assets: Option<&String>, mut outputs: Vec<Box<dyn Output>>) -> Result<(), String> {
    let (width, height) = render_size(f, &outputs)?;
    let clocked = outputs.iter().find_map(|o| o.frame_rate());
    let fps: f64 = match clocked {
        Some(r) => r,
        None => flag(f, "fps", Some(60.0))?,
    };
    let seconds: Option<f64> = f.get("seconds").map(|s| s.parse().map_err(|_| format!("bad --seconds: {}", s))).transpose()?;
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
    let mut watch = f.contains_key("watch").then(|| window::Watch::new(std::path::PathBuf::from(path)));
    let control = control_addr(f).map(|a| control::Control::listen(&a, p.engine.ops.len())).transpose()?;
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

/// Connects to a Syphon server and writes its next frame as PNG (checks --syphon from another process).
#[cfg(all(target_os = "macos", feature = "syphon"))]
fn syphon_grab(f: &HashMap<String, String>) -> Result<(), String> {
    let out: String = flag(f, "out", None)?;
    let server = f.get("server").cloned().unwrap_or_default();
    let timeout: f64 = flag(f, "timeout", Some(5.0))?;
    let start = Instant::now();
    let client = loop {
        syphon::pump(0.1);
        if let Some(c) = syphon::SyphonClient::connect(&server) {
            break c;
        }
        if start.elapsed().as_secs_f64() > timeout {
            return Err(format!("no Syphon server matching \"{}\"", server));
        }
    };
    while !client.has_new_frame() {
        syphon::pump(0.02);
        if start.elapsed().as_secs_f64() > timeout {
            return Err("Syphon server sent no frame".into());
        }
    }
    let (w, h, rgba) = client.read_rgba().ok_or("Syphon server has no surface")?;
    std::fs::write(&out, png::encode_rgba(w, h, &rgba)).map_err(|e| format!("{}: {}", out, e))?;
    eprintln!("{}x{} -> {}", w, h, out);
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

#[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
fn decklink_setup(f: &HashMap<String, String>) -> Result<(), String> {
    decklink_setup::run(f)
}

#[cfg(not(all(any(target_os = "macos", target_os = "linux"), feature = "decklink")))]
fn decklink_setup(_f: &HashMap<String, String>) -> Result<(), String> {
    decklink_list()
}

#[cfg(not(all(target_os = "macos", feature = "syphon")))]
fn syphon_list() -> Result<(), String> {
    Err("Syphon needs macOS and the \"syphon\" feature".into())
}

#[cfg(not(all(target_os = "macos", feature = "syphon")))]
fn syphon_grab(_f: &HashMap<String, String>) -> Result<(), String> {
    syphon_list()
}

/// "1,30,60" or "1-180" (inclusive) or a mix of both.
fn frame_list(spec: &str) -> Result<Vec<u64>, String> {
    let mut v = vec![];
    for part in spec.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()) {
        let bad = || format!("bad frame spec: {}", part);
        if let Some((a, b)) = part.split_once('-') {
            let (a, b): (u64, u64) = (a.parse().map_err(|_| bad())?, b.parse().map_err(|_| bad())?);
            v.extend(a..=b);
        } else {
            v.push(part.parse().map_err(|_| bad())?);
        }
    }
    Ok(v)
}

/// Cross-dissolve between patches: the first --patch plays, the next one fades in.
///   mix --patch a.json --patch b.json --fade <start_s>:<duration_s> [--curve linear|smooth]
///       --out <dir> --frames <spec> [--width w --height h]
fn mix(f: &HashMap<String, String>) -> Result<(), String> {
    let out: String = flag(f, "out", None)?;
    seed_random(f, false)?;
    let width: i32 = flag(f, "width", Some(640))?;
    let height: i32 = flag(f, "height", Some(360))?;
    let frames = frame_list(&flag::<String>(f, "frames", Some("1-180".into()))?)?;
    let patches: Vec<&str> = f.get("patch").map(|s| s.split('\n').collect()).unwrap_or_default();
    if patches.len() != 2 {
        return Err("mix needs exactly two --patch files (from, to)".into());
    }
    let fade = flag::<String>(f, "fade", Some("1:1".into()))?;
    let (start, duration) = fade.split_once(':').ok_or("--fade expects start:duration in seconds")?;
    let curve = match f.get("curve").map(|s| s.as_str()) {
        Some("smooth") => mixer::Curve::Smooth,
        _ => mixer::Curve::Linear,
    };
    let xf = mixer::Crossfade {
        from: 0,
        to: 1,
        start: start.parse().map_err(|_| "bad fade start")?,
        duration: duration.parse().map_err(|_| "bad fade duration")?,
        curve,
    };
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let headless = gl::Headless::new(width, height)?;
    let mut m = mixer::Mixer::new(&headless.gl)?;
    let mut unsupported = vec![];
    for p in &patches {
        let (e, report) = load_patch(&headless, p, f.get("assets"))?;
        unsupported.extend(report.unsupported);
        m.add_layer(e, width, height)?;
    }
    let last = *frames.iter().max().unwrap_or(&0);
    let mut sink = output::PngSequence { dir: out.clone(), frames: frames.clone() };
    for k in 1..=last {
        xf.apply(&mut m, k as f64 / FPS);
        m.frame(&headless.gl, CLOCK_BASE, FPS, headless.fbo, width, height);
        sink.present(&headless, headless.fbo, k)?;
    }
    if !unsupported.is_empty() {
        eprintln!("warning: unsupported ops: {}", unsupported.join(", "));
    }
    Ok(())
}

/// `render --pace <ms>`: a pause after each frame, at least that long and five times what the frame took, so that the GPU
/// is free for a show most of the time (its scheduler knows no priority of ours).
fn pause(gl: &gl::Headless, began: Instant, pace: u64) {
    if pace > 0 {
        unsafe { (gl.gl.Finish)() };
        std::thread::sleep(std::time::Duration::from_millis(pace).max(began.elapsed() * 5));
    }
}

/// `render` for a shader (an ISF .fs, Shadertoy image.glsl): frame k at k / FPS seconds, as for patches;
/// `--params '{"name": value}'` sets its controls before the first frame. report.json as for patches (no ops).
fn render_shader(f: &HashMap<String, String>, path: &str) -> Result<(), String> {
    let out: String = flag(f, "out", None)?;
    let frames = frame_list(&flag::<String>(f, "frames", Some("1,30,60,120".into()))?)?;
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let headless = gl::Headless::new(flag(f, "width", Some(640))?, flag(f, "height", Some(360))?)?;
    let mut c = sources::open(&headless, path)?;
    if let Some(p) = f.get("params") {
        let v: serde_json::Value = serde_json::from_str(p).map_err(|e| format!("--params: {}", e))?;
        for (name, value) in v.as_object().ok_or("--params: a JSON object {name: value}")? {
            c.set_param(name, value);
        }
    }
    headless.bind_default();
    let mut sink = output::PngSequence { dir: out.clone(), frames: frames.clone() };
    let mut errors = vec![];
    let pace = flag(f, "pace", Some(0))?;
    for k in 1..=*frames.iter().max().unwrap_or(&0) {
        let began = Instant::now();
        c.frame(k as f64 / FPS, headless.fbo);
        errors.extend(c.take_log());
        sink.present(&headless, headless.fbo, k)?;
        pause(&headless, began, pace);
    }
    errors.extend(c.note());
    let list = errors.iter().map(|s| json_string(s)).collect::<Vec<_>>().join(",");
    std::fs::write(format!("{}/report.json", out), format!("{{\"unsupportedOps\":[],\"errors\":[{}],\"renderer\":{}}}\n", list, json_string(&headless.gl.string(gl::RENDERER))))
        .map_err(|e| e.to_string())
}

fn render(f: &HashMap<String, String>) -> Result<(), String> {
    let path: String = flag(f, "patch", None)?;
    if sources::Kind::of(std::path::Path::new(&path)) != sources::Kind::Cables {
        return render_shader(f, &path);
    }
    let out: String = flag(f, "out", None)?;
    seed_random(f, false)?;
    let frames = frame_list(&flag::<String>(f, "frames", Some("1,30,60,120".into()))?)?;
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let (mut e, headless, report) = load(f)?;
    headless.bind_default();
    let last = *frames.iter().max().unwrap_or(&0);
    let mut sink = output::PngSequence { dir: out.clone(), frames: frames.clone() };
    let trace = std::env::var_os("CONF_TRACE_RANDOM").is_some();
    if trace {
        eprintln!("random draws after load: {}", engine::random_draws());
    }
    // frames the reference ran at t=0 while its loading looked stalled (meta.json loadFrames)
    let load_frames: u64 = flag(f, "load-frames", Some(0))?;
    for _ in 0..load_frames {
        e.frame(CLOCK_BASE);
    }
    e.loading = false;
    let pace = flag(f, "pace", Some(0))?;
    for k in 1..=last {
        let began = Instant::now();
        e.frame(CLOCK_BASE + k as f64 / FPS);
        if trace {
            eprintln!("random draws after frame {}: {}", k, engine::random_draws());
        }
        sink.present(&headless, headless.fbo, k)?;
        pause(&headless, began, pace);
    }
    let mut errors = e.log.clone();
    errors.extend(e.cgl.errors.iter().cloned());
    errors.extend(report.warnings.iter().cloned());
    let list = |v: &[String]| v.iter().map(|s| json_string(s)).collect::<Vec<_>>().join(",");
    let renderer = headless.gl.string(gl::RENDERER);
    std::fs::write(
        format!("{}/report.json", out),
        format!("{{\"unsupportedOps\":[{}],\"errors\":[{}],\"renderer\":{}}}\n", list(&report.unsupported), list(&errors), json_string(&renderer)),
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Renders `frames` frames as fast as possible and records per-frame timings.
fn bench(f: &HashMap<String, String>) -> Result<(), String> {
    let out: String = flag(f, "out", None)?;
    let frames: u64 = flag(f, "frames", Some(600))?;
    let warmup: u64 = flag(f, "warmup", Some(60))?;
    let t_load = Instant::now();
    let (mut e, headless, report) = load(f)?;
    let load_ms = t_load.elapsed().as_secs_f64() * 1000.0;
    headless.bind_default();
    e.loading = false;
    let (mut cpu, mut total) = (vec![], vec![]);
    for k in 1..=(warmup + frames) {
        let t0 = Instant::now();
        e.frame(CLOCK_BASE + k as f64 / FPS);
        let t1 = Instant::now();
        unsafe { (headless.gl.Finish)() };
        let t2 = Instant::now();
        if k > warmup {
            cpu.push((t1 - t0).as_secs_f64() * 1000.0);
            total.push((t2 - t0).as_secs_f64() * 1000.0);
        }
    }
    let nums = |v: &[f64]| v.iter().map(|x| format!("{:.4}", x)).collect::<Vec<_>>().join(",");
    let list = |v: &[String]| v.iter().map(|s| json_string(s)).collect::<Vec<_>>().join(",");
    std::fs::write(
        &out,
        format!(
            "{{\"runtime\":\"native\",\"renderer\":{},\"loadMs\":{:.3},\"ops\":{},\"unsupportedOps\":[{}],\"cpuMs\":[{}],\"totalMs\":[{}]}}\n",
            json_string(&headless.gl.string(gl::RENDERER)),
            load_ms,
            e.ops.len(),
            list(&report.unsupported),
            nums(&cpu),
            nums(&total)
        ),
    )
    .map_err(|e| e.to_string())
}

fn json_string(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

#[cfg(test)]
mod flag_tests {
    use super::*;

    fn args(a: &str) -> Vec<String> {
        a.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn unknown_flags_are_errors() {
        assert!(flags_of("play", &args("--patch p.json --fullscreen --display 1")).is_ok());
        let e = flags_of("play", &args("--patch p.json --fullscren")).unwrap_err();
        assert!(e.contains("unknown flag --fullscren"), "{}", e);
        assert!(flags_of("live", &args("--show s --web 8600 --pin 1234")).is_ok());
        assert!(flags_of("render", &args("--patch a --out o --width 1 --height 1 --frames 1 --params {}")).is_ok());
        assert!(flags_of("render", &args("--patch a --fullscreen --x")).unwrap_err().contains("flags --fullscreen --x"));
    }
}
