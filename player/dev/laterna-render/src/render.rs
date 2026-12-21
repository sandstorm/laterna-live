//! `render`: frames of a patch or shader as frame_NNNN.png, and report.json (unsupported ops, errors, renderer).

use std::time::Instant;

use laterna_base_gl::{self as gl, OffscreenGlContext};
use laterna_base_media::png;
use laterna_source::{Env, ParamValue};
use laterna_source_cables::{engine, Patch};

use crate::cli::RenderArgs;
use crate::frames::{frame_list, seconds};
use crate::json::{json_list, json_string};
use crate::sound::Heard;
use crate::source_kinds::{self, CLOCK_BASE};

/// A cables patch on a new context of this size, drawing into its framebuffer, running as `env` says.
pub fn load(patch: &str, assets: Option<&str>, width: i32, height: i32, no_draw: bool, env: Env) -> Result<(engine::Engine, OffscreenGlContext, engine::LoadReport), String> {
    let ctx = OffscreenGlContext::new(width, height)?;
    let (p, report) = Patch::load(&ctx, patch, assets.map(std::path::Path::new), CLOCK_BASE, env)?;
    let mut e = p.engine;
    e.cgl.target_fbo = ctx.fbo;
    e.cgl.skip_draws = no_draw;
    Ok((e, ctx, report))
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

pub fn render(a: &RenderArgs) -> Result<(), String> {
    if source_kinds::Kind::of(std::path::Path::new(&a.patch)) != source_kinds::Kind::Cables {
        return render_shader(a);
    }
    let frames = frame_list(&a.frames)?;
    std::fs::create_dir_all(&a.out).map_err(|e| e.to_string())?;
    let mut heard = Heard::new(&a.hearing)?;
    let env = heard.env(Env::render(a.seed.unwrap_or(Env::PROTOCOL_SEED)));
    let (mut e, ctx, report) = load(&a.patch, a.assets.as_deref(), a.width, a.height, a.no_draw, env)?;
    (e.audio_level, e.sound_follow) = (heard.level, heard.follow);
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
        heard.play_to(seconds(k));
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
    let mut heard = Heard::new(&a.hearing)?;
    let mut c = source_kinds::open(&ctx, &a.patch, heard.env(Env::render(a.seed.unwrap_or(Env::PROTOCOL_SEED))))?;
    c.set_audio_level(heard.level);
    c.set_sound_follow(heard.follow);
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
        heard.play_to(seconds(k));
        c.frame(seconds(k), ctx.fbo);
        errors.extend(c.take_log());
        save(&ctx, &a.out, &frames, k)?;
        pause(&ctx, began, a.pace);
    }
    errors.extend(c.note());
    write_report(&a.out, &[], &errors, &ctx.gl.string(gl::RENDERER))
}
