//! `bench`: a patch rendered as fast as possible, the CPU and total time of each frame as JSON.

use std::time::Instant;

use laterna_base_gl as gl;
use laterna_source::Env;

use crate::cli::BenchArgs;
use crate::frames::seconds;
use crate::json::{json_list, json_string};
use crate::render::load;
use crate::sound::Heard;
use crate::source_kinds::CLOCK_BASE;

/// Renders `frames` frames as fast as possible and records per-frame timings.
pub fn bench(a: &BenchArgs) -> Result<(), String> {
    let t_load = Instant::now();
    let mut heard = Heard::new(&a.hearing)?;
    let (mut e, ctx, report) = load(&a.patch, a.assets.as_deref(), a.width, a.height, a.no_draw, heard.env(Env::render(Env::PROTOCOL_SEED)))?;
    (e.audio_level, e.sound_follow) = (heard.level, heard.follow);
    let load_ms = t_load.elapsed().as_secs_f64() * 1000.0;
    ctx.bind_default();
    e.loading = false;
    let (mut cpu, mut total) = (vec![], vec![]);
    for k in 1..=(a.warmup + a.frames) {
        heard.play_to(seconds(k));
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
