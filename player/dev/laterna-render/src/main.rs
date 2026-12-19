//! laterna-render: Laterna Live's development binary. Renders frames of a cables patch, an ISF or a Shadertoy shader
//! to PNG on the protocol clock (docs/protocol.md), times frames, lists the ported ops. Callers: the conformance
//! harness, the switcher's thumbnails (thumbnails.rs starts it from the folder of the running `laterna`), tutorial
//! stills, ProRes renders, the corpus op table. It links only the source crates, not the switcher.

use clap::{Args, Parser, Subcommand};
use laterna_source_cables::{engine, ops, Patch};
use laterna_base_gl::{self as gl, OffscreenGlContext};
use laterna_base_media::png;
use laterna_source::{Env, ParamValue};
use std::time::Instant;

/// What a folder holds and how it becomes a source: shared with the switcher.
#[allow(dead_code)] // the switcher's part of it
#[path = "../../../src/source_kinds.rs"]
mod source_kinds;

use laterna_algo_frametime::{FrameTime, Rate};
use source_kinds::CLOCK_BASE;

/// The protocol's frame rate: frame k runs k/60 s after the start.
const RATE: Rate = Rate::per_second(60);

/// Seconds from the start to frame `k` (cables patches add `CLOCK_BASE`).
fn seconds(k: u64) -> f64 {
    FrameTime::new(k as i64, RATE).seconds()
}

#[derive(Parser)]
#[command(name = "laterna-render", version, about = "Frames of a patch or shader as PNG on the protocol clock, frame times, the ported ops (docs/protocol.md)")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// The ported ops as a JSON array of names.
    ListOps,
    /// Frames as frame_NNNN.png plus report.json; frame k runs at 10 s + k/60 s.
    Render(RenderArgs),
    /// Renders frames as fast as possible and writes per-frame timings as JSON.
    Bench(BenchArgs),
}

#[derive(Args)]
struct RenderArgs {
    /// patch.json, an ISF .fs or a Shadertoy image.glsl
    #[arg(long)]
    patch: String,
    /// folder for frame_NNNN.png and report.json
    #[arg(long)]
    out: String,
    #[arg(long, default_value_t = 640)]
    width: i32,
    #[arg(long, default_value_t = 360)]
    height: i32,
    /// "1,30,60" or "1-180" (inclusive) or both
    #[arg(long, default_value = "1,30,60,120")]
    frames: String,
    /// folder the patch's files resolve against (default: the patch file's folder)
    #[arg(long)]
    assets: Option<String>,
    /// frames the reference ran at t=0 while its loading looked stalled (meta.json loadFrames)
    #[arg(long, default_value_t = 0)]
    load_frames: u64,
    /// run the ops, skip the draw calls
    #[arg(long)]
    no_draw: bool,
    /// Math.random seed (default: the protocol's fixed one)
    #[arg(long)]
    seed: Option<u32>,
    /// a shader's controls before the first frame: '{"name": value}'
    #[arg(long)]
    params: Option<String>,
    /// a pause after each frame of at least this many ms and five times the frame's time (the GPU stays free for a show)
    #[arg(long, default_value_t = 0)]
    pace: u64,
}

#[derive(Args)]
struct BenchArgs {
    #[arg(long)]
    patch: String,
    /// the JSON file to write
    #[arg(long)]
    out: String,
    #[arg(long, default_value_t = 640)]
    width: i32,
    #[arg(long, default_value_t = 360)]
    height: i32,
    /// frames measured
    #[arg(long, default_value_t = 600)]
    frames: u64,
    /// frames run before measuring
    #[arg(long, default_value_t = 60)]
    warmup: u64,
    #[arg(long)]
    assets: Option<String>,
    #[arg(long)]
    no_draw: bool,
}

fn main() {
    let result = match Cli::parse().command {
        Command::ListOps => list_ops(),
        Command::Render(a) => render(&a),
        Command::Bench(a) => bench(&a),
    };
    if let Err(e) = result {
        eprintln!("error: {}", e);
        std::process::exit(1);
    }
}

fn list_ops() -> Result<(), String> {
    let mut names: Vec<_> = ops::registry().keys().copied().collect();
    names.sort();
    println!("[{}]", names.iter().map(|n| format!("\"{}\"", n)).collect::<Vec<_>>().join(","));
    Ok(())
}

/// A cables patch on a new context of this size, drawing into its framebuffer; Math.random starts at `seed`.
fn load(patch: &str, assets: Option<&str>, width: i32, height: i32, no_draw: bool, seed: u32) -> Result<(engine::Engine, OffscreenGlContext, engine::LoadReport), String> {
    let ctx = OffscreenGlContext::new(width, height)?;
    let (p, report) = Patch::load(&ctx, patch, assets.map(std::path::Path::new), CLOCK_BASE, Env::render(seed))?;
    let mut e = p.engine;
    e.cgl.target_fbo = ctx.fbo;
    e.cgl.skip_draws = no_draw;
    Ok((e, ctx, report))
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

/// Writes the context's framebuffer as `<out>/frame_NNNN.png` when frame `k` is one of `frames`.
fn save(ctx: &OffscreenGlContext, out: &str, frames: &[u64], k: u64) -> Result<(), String> {
    if !frames.contains(&k) {
        return Ok(());
    }
    let file = format!("{}/frame_{:04}.png", out, k);
    let rgba = ctx.read_rgba_from(ctx.fbo);
    std::fs::write(&file, png::encode_rgba(ctx.width as u32, ctx.height as u32, &rgba)).map_err(|e| format!("{}: {}", file, e))
}

/// `--pace <ms>`: a pause after each frame, at least that long and five times what the frame took, so that the GPU
/// is free for a show most of the time (its scheduler knows no priority of ours).
fn pause(ctx: &OffscreenGlContext, began: Instant, pace: u64) {
    if pace > 0 {
        unsafe { (ctx.gl.Finish)() };
        std::thread::sleep(std::time::Duration::from_millis(pace).max(began.elapsed() * 5));
    }
}

fn write_report(out: &str, unsupported: &[String], errors: &[String], renderer: &str) -> Result<(), String> {
    std::fs::write(
        format!("{}/report.json", out),
        format!("{{\"unsupportedOps\":[{}],\"errors\":[{}],\"renderer\":{}}}\n", json_list(unsupported), json_list(errors), json_string(renderer)),
    )
    .map_err(|e| e.to_string())
}

fn render(a: &RenderArgs) -> Result<(), String> {
    if source_kinds::Kind::of(std::path::Path::new(&a.patch)) != source_kinds::Kind::Cables {
        return render_shader(a);
    }
    let frames = frame_list(&a.frames)?;
    std::fs::create_dir_all(&a.out).map_err(|e| e.to_string())?;
    let (mut e, ctx, report) = load(&a.patch, a.assets.as_deref(), a.width, a.height, a.no_draw, a.seed.unwrap_or(Env::PROTOCOL_SEED))?;
    ctx.bind_default();
    let trace = std::env::var_os("CONF_TRACE_RANDOM").is_some();
    if trace {
        eprintln!("random draws after load: {}", engine::random_draws());
    }
    for _ in 0..a.load_frames {
        e.frame(CLOCK_BASE);
    }
    e.loading = false;
    for k in 1..=*frames.iter().max().unwrap_or(&0) {
        let began = Instant::now();
        e.frame(CLOCK_BASE + seconds(k));
        if trace {
            eprintln!("random draws after frame {}: {}", k, engine::random_draws());
        }
        save(&ctx, &a.out, &frames, k)?;
        pause(&ctx, began, a.pace);
    }
    let mut errors = e.log.clone();
    errors.extend(e.cgl.errors.iter().cloned());
    errors.extend(report.warnings.iter().cloned());
    write_report(&a.out, &report.unsupported, &errors, &ctx.gl.string(gl::RENDERER))
}

/// `render` for a shader (an ISF .fs, Shadertoy image.glsl): frame k at k/60 s, as for patches;
/// `--params '{"name": value}'` sets its controls before the first frame. report.json as for patches (no ops).
fn render_shader(a: &RenderArgs) -> Result<(), String> {
    let frames = frame_list(&a.frames)?;
    std::fs::create_dir_all(&a.out).map_err(|e| e.to_string())?;
    let ctx = OffscreenGlContext::new(a.width, a.height)?;
    let mut c = source_kinds::open(&ctx, &a.patch, Env::render(a.seed.unwrap_or(Env::PROTOCOL_SEED)))?;
    if let Some(p) = &a.params {
        let v: serde_json::Value = serde_json::from_str(p).map_err(|e| format!("--params: {}", e))?;
        for (name, value) in v.as_object().ok_or("--params: a JSON object {name: value}")? {
            c.set_param(name, &ParamValue::from_json(value).map_err(|e| format!("--params {}: {}", name, e))?);
        }
    }
    ctx.bind_default();
    let mut errors = vec![];
    for k in 1..=*frames.iter().max().unwrap_or(&0) {
        let began = Instant::now();
        c.frame(seconds(k), ctx.fbo);
        errors.extend(c.take_log());
        save(&ctx, &a.out, &frames, k)?;
        pause(&ctx, began, a.pace);
    }
    errors.extend(c.note());
    write_report(&a.out, &[], &errors, &ctx.gl.string(gl::RENDERER))
}

/// Renders `frames` frames as fast as possible and records per-frame timings.
fn bench(a: &BenchArgs) -> Result<(), String> {
    let t_load = Instant::now();
    let (mut e, ctx, report) = load(&a.patch, a.assets.as_deref(), a.width, a.height, a.no_draw, Env::PROTOCOL_SEED)?;
    let load_ms = t_load.elapsed().as_secs_f64() * 1000.0;
    ctx.bind_default();
    e.loading = false;
    let (mut cpu, mut total) = (vec![], vec![]);
    for k in 1..=(a.warmup + a.frames) {
        let t0 = Instant::now();
        e.frame(CLOCK_BASE + seconds(k));
        let t1 = Instant::now();
        unsafe { (ctx.gl.Finish)() };
        let t2 = Instant::now();
        if k > a.warmup {
            cpu.push((t1 - t0).as_secs_f64() * 1000.0);
            total.push((t2 - t0).as_secs_f64() * 1000.0);
        }
    }
    let nums = |v: &[f64]| v.iter().map(|x| format!("{:.4}", x)).collect::<Vec<_>>().join(",");
    std::fs::write(
        &a.out,
        format!(
            "{{\"runtime\":\"native\",\"renderer\":{},\"loadMs\":{:.3},\"ops\":{},\"unsupportedOps\":[{}],\"cpuMs\":[{}],\"totalMs\":[{}]}}\n",
            json_string(&ctx.gl.string(gl::RENDERER)),
            load_ms,
            e.ops.len(),
            json_list(&report.unsupported),
            nums(&cpu),
            nums(&total)
        ),
    )
    .map_err(|e| e.to_string())
}

fn json_list(v: &[String]) -> String {
    v.iter().map(|s| json_string(s)).collect::<Vec<_>>().join(",")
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
mod tests {
    use super::*;

    /// The protocol clock as it was computed before frame numbers: the same f64, bit for bit, so renders do not change.
    #[test]
    fn frame_times_are_bit_identical() {
        for k in 0..10_000u64 {
            assert_eq!(seconds(k).to_bits(), (k as f64 / 60.0).to_bits(), "shader frame {}", k);
            assert_eq!((CLOCK_BASE + seconds(k)).to_bits(), (CLOCK_BASE + k as f64 / 60.0).to_bits(), "patch frame {}", k);
        }
    }

    #[test]
    fn frame_lists() {
        assert_eq!(frame_list("1,30, 60").unwrap(), vec![1, 30, 60]);
        assert_eq!(frame_list("1-3,10").unwrap(), vec![1, 2, 3, 10]);
        assert!(frame_list("1-x").is_err());
    }

    #[test]
    fn flags_as_the_harness_passes_them() {
        let c = Cli::try_parse_from(["laterna-render", "render", "--patch", "a", "--out", "o", "--width", "1", "--height", "1", "--frames", "1", "--params", "{}", "--no-draw"]).unwrap();
        let Command::Render(r) = c.command else { panic!() };
        assert_eq!((r.width, r.no_draw, r.params.as_deref(), r.pace), (1, true, Some("{}"), 0));
        assert!(Cli::try_parse_from(["laterna-render", "render", "--patch", "a", "--out", "o", "--fullscreen"]).is_err(), "unknown flags are errors");
        assert!(Cli::try_parse_from(["laterna-render", "bench", "--patch", "a", "--out", "o.json", "--frames", "10", "--warmup", "2", "--no-draw"]).is_ok());
    }
}
