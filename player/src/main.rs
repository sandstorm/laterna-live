#![allow(dead_code)] // parts of the CGL port are not used by the current op set yet
//! cables-native: runs cables patches without a browser or JavaScript engine.
//!
//! Conformance CLI (see PROTOCOL.md):
//!   cables-native list-ops
//!   cables-native render --patch <file> --out <dir> --width <w> --height <h> --frames <k,k,...> [--assets <dir>]
//!   cables-native bench  --patch <file> --out <file.json> --width <w> --height <h> --frames <n> [--warmup <n>] [--no-draw]
//!
//! Window (real time, F = fullscreen, Esc = quit):
//!   cables-native play --patch <file> [--assets <dir>] [--width 1920 --height 1080] [--fullscreen] [--display <n>] [--no-vsync]
//!
//! Mixer:
//!   cables-native mix --patch a.json --patch b.json --fade <start_s>:<duration_s> [--curve linear|smooth] --out <dir> --frames <spec>

mod anim;
mod cgl;
mod engine;
mod gl;
mod fonts;
mod glm;
mod image;
mod mixer;
mod output;

use output::Output;
mod ops;
mod png;
mod shadermod; // --- materials ---
mod texture;
mod window;
mod gltf_load; // --- gltf ---

use std::collections::HashMap;
use std::time::Instant;

/// The protocol clock: frame k runs at 10 s + k/60 s (the reference page starts its clock at 10 s).
const CLOCK_BASE: f64 = 10.0;
const FPS: f64 = 60.0;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let result = match args.get(1).map(|s| s.as_str()) {
        Some("list-ops") => list_ops(),
        Some("render") => render(&flags(&args[2..])),
        Some("bench") => bench(&flags(&args[2..])),
        Some("mix") => mix(&flags(&args[2..])),
        Some("play") => play(&flags(&args[2..])),
        // diagnostic: decode an image file with the built-in decoders and write it as PNG
        Some("decode-image") => (|| {
            let (src, dst) = (args.get(2).ok_or("decode-image <in> <out.png>")?, args.get(3).ok_or("decode-image <in> <out.png>")?);
            let img = image::decode(&std::fs::read(src).map_err(|e| e.to_string())?)?;
            std::fs::write(dst, png::encode_rgba(img.width, img.height, &img.data)).map_err(|e| e.to_string())
        })(),
        _ => Err("usage: cables-native list-ops | render ... | bench ... | play ... | mix ... (see PROTOCOL.md)".into()),
    };
    if let Err(e) = result {
        eprintln!("error: {}", e);
        std::process::exit(1);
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
    let src = std::fs::read_to_string(path).map_err(|e| format!("{}: {}", path, e))?;
    let patch: serde_json::Value = serde_json::from_str(&src).map_err(|e| format!("{}: {}", path, e))?;
    // The GL function table is plain function pointers (Copy): every engine gets its own copy.
    let mut e = engine::Engine::new(cgl::Cgl::new(headless.gl, headless.width, headless.height));
    e.now = CLOCK_BASE;
    // assets resolve against --assets, or the patch file's folder
    e.assets_dir = Some(match assets {
        Some(a) => std::path::PathBuf::from(a),
        None => std::path::Path::new(path).parent().map(|p| p.to_path_buf()).unwrap_or_default(),
    });
    let report = e.load(&patch, &ops::registry());
    Ok((e, report))
}

/// Plays one patch in real time in a window or fullscreen (window.rs).
fn play(f: &HashMap<String, String>) -> Result<(), String> {
    let path: String = flag(f, "patch", None)?;
    let assets = f.get("assets").cloned();
    let opts = window::Options {
        width: flag(f, "width", Some(1920))?,
        height: flag(f, "height", Some(1080))?,
        fullscreen: f.contains_key("fullscreen"),
        display: f.get("display").map(|d| d.parse().map_err(|_| format!("bad --display: {}", d))).transpose()?,
        vsync: !f.contains_key("no-vsync"),
        title: format!("cables-native — {}", path),
    };
    window::run(opts, CLOCK_BASE, Box::new(move |headless| {
        let (e, report) = load_patch(headless, &path, assets.as_ref())?;
        if !report.unsupported.is_empty() {
            eprintln!("warning: unsupported ops: {}", report.unsupported.join(", "));
        }
        Ok(e)
    }))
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
        if frames.contains(&k) {
            let px = headless.read_rgba();
            sink.present(&output::Frame { index: k, width: width as u32, height: height as u32, rgba: &px })?;
        }
    }
    if !unsupported.is_empty() {
        eprintln!("warning: unsupported ops: {}", unsupported.join(", "));
    }
    Ok(())
}

fn render(f: &HashMap<String, String>) -> Result<(), String> {
    let out: String = flag(f, "out", None)?;
    let frames = frame_list(&flag::<String>(f, "frames", Some("1,30,60,120".into()))?)?;
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let (mut e, headless, report) = load(f)?;
    headless.bind_default();
    let last = *frames.iter().max().unwrap_or(&0);
    let mut sink = output::PngSequence { dir: out.clone(), frames: frames.clone() };
    for k in 1..=last {
        e.frame(CLOCK_BASE + k as f64 / FPS);
        if frames.contains(&k) {
            let px = headless.read_rgba();
            sink.present(&output::Frame { index: k, width: headless.width as u32, height: headless.height as u32, rgba: &px })?;
        }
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
