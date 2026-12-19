//! gpu-probe: can this machine measure GPU time, and how? Prints the GL renderer, whether timer queries
//! (EXT_disjoint_timer_query) exist and how many bits their counter has, then times a test shader at three loads
//! three ways: a timer query (GPU time), a fence polled from the CPU (when the GPU was done), glFinish (CPU wall
//! time). Usable timer queries grow with the load and stay at or below the other two. `--patch` times frames of a
//! real patch the same way, and what a timer query costs: the same frames with and without one around them.
//!
//!   cargo run --release --example gpu-probe -- [--width 1920 --height 1080] [--patch <patch.json> [--frames 120]]

use std::ffi::c_void;
use std::time::{Duration, Instant};

use clap::Parser;
use laterna_source_cables::Patch;
use laterna_base_gl::{self as gl, GLenum, GLint, GLuint, Gl, OffscreenGlContext};

/// The frame protocol's clock base (docs/protocol.md).
const CLOCK_BASE: f64 = 10.0;

/// Can this GPU time itself? Timer queries vs a fence vs glFinish on a test shader; --patch times a patch's frames.
#[derive(Parser)]
struct Args {
    #[arg(long, default_value_t = 1920)]
    width: i32,
    #[arg(long, default_value_t = 1080)]
    height: i32,
    /// also time this patch's frames (GPU, fence, glFinish, CPU)
    #[arg(long)]
    patch: Option<String>,
    /// frames of the patch
    #[arg(long, default_value_t = 120)]
    frames: i32,
    /// folder the patch's files resolve against (default: the patch file's folder)
    #[arg(long)]
    assets: Option<String>,
}

fn main() {
    if let Err(e) = run(&Args::parse()) {
        eprintln!("error: {}", e);
        std::process::exit(1);
    }
}

const TIME_ELAPSED: GLenum = 0x88BF;
const QUERY_COUNTER_BITS: GLenum = 0x8864;
const QUERY_RESULT: GLenum = 0x8866;
const QUERY_RESULT_AVAILABLE: GLenum = 0x8867;
const GPU_DISJOINT: GLenum = 0x8FBB;
const SYNC_GPU_COMMANDS_COMPLETE: GLenum = 0x9117;
const SYNC_FLUSH_COMMANDS_BIT: GLuint = 1;
const ALREADY_SIGNALED: GLenum = 0x911A;
const CONDITION_SATISFIED: GLenum = 0x911C;

/// The query entry points (core ES 3 for most; the 64-bit result and the counter bits are extension functions).
struct Queries {
    gen: unsafe extern "C" fn(i32, *mut GLuint),
    del: unsafe extern "C" fn(i32, *const GLuint),
    begin: unsafe extern "C" fn(GLenum, GLuint),
    end: unsafe extern "C" fn(GLenum),
    get_u32: unsafe extern "C" fn(GLuint, GLenum, *mut u32),
    get_u64: Option<unsafe extern "C" fn(GLuint, GLenum, *mut u64)>,
    get_iv: Option<unsafe extern "C" fn(GLenum, GLenum, *mut GLint)>,
    client_wait: unsafe extern "C" fn(*mut c_void, GLuint, u64) -> GLenum,
}

impl Queries {
    unsafe fn load(h: &OffscreenGlContext) -> Result<Queries, String> {
        let p = |n: &str| h.proc_address(n);
        let req = |n: &str| {
            let f = p(n);
            if f.is_null() {
                Err(format!("missing {}", n))
            } else {
                Ok(f)
            }
        };
        Ok(Queries {
            gen: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(i32, *mut GLuint)>(req("glGenQueries")?),
            del: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(i32, *const GLuint)>(req("glDeleteQueries")?),
            begin: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(GLenum, GLuint)>(req("glBeginQuery")?),
            end: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(GLenum)>(req("glEndQuery")?),
            get_u32: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(GLuint, GLenum, *mut u32)>(req("glGetQueryObjectuiv")?),
            get_u64: Some(p("glGetQueryObjectui64vEXT")).filter(|f| !f.is_null()).map(|f| std::mem::transmute::<*mut c_void, unsafe extern "C" fn(GLuint, GLenum, *mut u64)>(f)),
            get_iv: Some(p("glGetQueryivEXT")).filter(|f| !f.is_null()).map(|f| std::mem::transmute::<*mut c_void, unsafe extern "C" fn(GLenum, GLenum, *mut GLint)>(f)),
            client_wait: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void, GLuint, u64) -> GLenum>(req("glClientWaitSync")?),
        })
    }
}

/// The three measurements of one piece of GPU work, ms.
#[derive(Default, Clone, Copy)]
struct Sample {
    /// the timer query (None: not available, disjoint, or no result within 10 s)
    query: Option<f64>,
    /// submit → the fence signaled (polled from the CPU)
    fence: f64,
    /// submit → glFinish returned
    finish: f64,
}

/// Runs `work` three times: inside a timer query (if any), then with a fence, then with glFinish.
unsafe fn measure(g: &Gl, q: &Queries, timer: bool, work: &mut dyn FnMut()) -> Sample {
    let mut s = Sample::default();
    (g.Finish)();
    if timer {
        let mut id = 0;
        (q.gen)(1, &mut id);
        let mut dis: GLint = 0;
        (g.GetIntegerv)(GPU_DISJOINT, &mut dis); // reading clears it
        (q.begin)(TIME_ELAPSED, id);
        work();
        (q.end)(TIME_ELAPSED);
        (g.Flush)();
        let t = Instant::now();
        let mut avail = 0u32;
        while avail == 0 && t.elapsed() < Duration::from_secs(10) {
            (q.get_u32)(id, QUERY_RESULT_AVAILABLE, &mut avail);
            if avail == 0 {
                std::thread::sleep(Duration::from_micros(200));
            }
        }
        (g.GetIntegerv)(GPU_DISJOINT, &mut dis);
        if avail != 0 && dis == 0 {
            let ns = match q.get_u64 {
                Some(f) => {
                    let mut v = 0u64;
                    f(id, QUERY_RESULT, &mut v);
                    v as f64
                }
                None => {
                    let mut v = 0u32;
                    (q.get_u32)(id, QUERY_RESULT, &mut v);
                    v as f64
                }
            };
            s.query = Some(ns / 1e6);
        }
        (q.del)(1, &id);
        (g.Finish)();
    }
    let t = Instant::now();
    work();
    let f = (g.FenceSync)(SYNC_GPU_COMMANDS_COMPLETE, 0);
    let mut flags = SYNC_FLUSH_COMMANDS_BIT;
    loop {
        let r = (q.client_wait)(f, flags, 0);
        flags = 0;
        if r == ALREADY_SIGNALED || r == CONDITION_SATISFIED || t.elapsed() > Duration::from_secs(5) {
            break;
        }
        std::thread::sleep(Duration::from_micros(100));
    }
    s.fence = t.elapsed().as_secs_f64() * 1000.0;
    (g.DeleteSync)(f);
    let t = Instant::now();
    work();
    (g.Finish)();
    s.finish = t.elapsed().as_secs_f64() * 1000.0;
    s
}

const VS: &str = "#version 300 es\nvoid main() { vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2)); gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0); }\n";
const FS: &str = "#version 300 es\nprecision highp float;\nuniform float n;\nout vec4 c;\nvoid main() {\n  vec2 p = gl_FragCoord.xy * 0.001;\n  float a = 0.0;\n  for (float i = 0.0; i < 4096.0; i++) { if (i >= n) break; a += sin(p.x * i + a) * cos(p.y + i * 0.37); }\n  c = vec4(fract(a), 0.0, 0.0, 1.0);\n}\n";

unsafe fn program(g: &Gl) -> Result<GLuint, String> {
    g.program(VS, FS).map_err(|e| format!("test shader: {}", e))
}

fn ms(v: Option<f64>) -> String {
    v.map_or("     -".into(), |v| format!("{:6.2}", v))
}

fn run(a: &Args) -> Result<(), String> {
    let (w, h) = (a.width, a.height);
    let h_ = OffscreenGlContext::new(w, h)?;
    let g = &h_.gl;
    println!("renderer   {}", g.string(gl::RENDERER));
    println!("version    {}", g.string(0x1F02));
    println!("vendor     {}", g.string(0x1F00));
    let ext = g.string(gl::EXTENSIONS);
    let has_ext = ext.split_whitespace().any(|e| e == "GL_EXT_disjoint_timer_query");
    println!("GL_EXT_disjoint_timer_query: {}", if has_ext { "yes" } else { "no" });
    let q = unsafe { Queries::load(&h_)? };
    let mut bits = 0;
    if let (true, Some(iv)) = (has_ext, q.get_iv) {
        unsafe { iv(TIME_ELAPSED, QUERY_COUNTER_BITS, &mut bits) };
    }
    if has_ext {
        println!("timer counter bits: {}{}", bits, if bits == 0 { " (no usable counter)" } else { "" });
    }
    let timer = has_ext && bits > 0;

    println!("\ntest shader, {}x{} (ms; the query is GPU time, the fence and glFinish include waiting):", w, h);
    println!("  load      query   fence  glFinish");
    let prog = unsafe { program(g)? };
    let mut vao = 0;
    let loc = unsafe {
        (g.GenVertexArrays)(1, &mut vao);
        (g.GetUniformLocation)(prog, c"n".as_ptr())
    };
    let mut rows = vec![];
    for n in [8.0f32, 32.0, 128.0] {
        let mut work = || unsafe {
            (g.BindFramebuffer)(gl::FRAMEBUFFER, h_.fbo);
            (g.Viewport)(0, 0, w, h);
            (g.Disable)(gl::BLEND);
            (g.Disable)(gl::DEPTH_TEST);
            (g.UseProgram)(prog);
            (g.BindVertexArray)(vao);
            (g.Uniform1f)(loc, n);
            (g.DrawArrays)(gl::TRIANGLES, 0, 3);
        };
        // the first run compiles and warms up
        unsafe { measure(g, &q, timer, &mut work) };
        let runs: Vec<Sample> = (0..5).map(|_| unsafe { measure(g, &q, timer, &mut work) }).collect();
        let med = |get: &dyn Fn(&Sample) -> Option<f64>| {
            let mut v: Vec<f64> = runs.iter().filter_map(get).collect();
            v.sort_by(|a, b| a.total_cmp(b));
            v.get(v.len() / 2).copied()
        };
        let s = (med(&|s| s.query), med(&|s| Some(s.fence)).unwrap_or(0.0), med(&|s| Some(s.finish)).unwrap_or(0.0));
        println!("  {:>4}x   {}  {:6.2}  {:8.2}", n as i32 / 8, ms(s.0), s.1, s.2);
        rows.push(s);
    }

    // a verdict: the query grows with the load and is not above the fence (allowing a little for clock skew)
    let verdict = if !timer {
        "timer queries: not available here; GPU time can only be estimated with the fence (when the GPU was done)"
    } else if rows.iter().any(|r| r.0.is_none()) {
        "timer queries: exist, but gave no result (or a disjoint) here; use the fence"
    } else {
        let qv: Vec<f64> = rows.iter().map(|r| r.0.unwrap()).collect();
        let grows = qv[2] > qv[0] * 2.0 && qv[2] > 0.05;
        let sane = rows.iter().all(|r| r.0.unwrap() <= r.1 * 1.2 + 0.5);
        match (grows, sane) {
            (true, true) => "timer queries: usable (they grow with the load and stay below the fence time)",
            (false, _) => "timer queries: exist, but do not follow the load (zeros or coarse); use the fence",
            (true, false) => "timer queries: exist, but read more than the wall time; not trustworthy here",
        }
    };
    println!("\n{}", verdict);

    if let Some(path) = &a.patch {
        let frames = a.frames.max(1);
        let (p, report) = Patch::load(&h_, path, a.assets.as_deref().map(std::path::Path::new), CLOCK_BASE, laterna_source::Env::render(laterna_source::Env::PROTOCOL_SEED))?;
        let mut e = p.engine;
        if !report.unsupported.is_empty() {
            println!("unsupported ops: {}", report.unsupported.join(", "));
        }
        e.cgl.target_fbo = h_.fbo;
        e.loading = false;
        e.fps_limit_slack_ms = 1.0;
        println!("\n{}: {} frames at {}x{}", path, frames, w, h);
        let t0 = Instant::now();
        let mut all = vec![];
        let mut cpu = vec![];
        for _ in 0..frames {
            let mut work = || {
                let t = Instant::now();
                e.frame(CLOCK_BASE + t0.elapsed().as_secs_f64());
                cpu.push(t.elapsed().as_secs_f64() * 1000.0);
            };
            all.push(unsafe { measure(g, &q, timer, &mut work) });
        }
        // the first frames load textures and compile shaders
        let skip = (frames / 10).min(10) as usize;
        let rest = &all[skip.min(all.len() - 1)..];
        let stat = |v: Vec<f64>| -> String {
            if v.is_empty() {
                return "     -       -".into();
            }
            let mean = v.iter().sum::<f64>() / v.len() as f64;
            let max = v.iter().cloned().fold(0.0, f64::max);
            format!("{:6.2}  {:6.2}", mean, max)
        };
        let cpu_rest: Vec<f64> = cpu.chunks(if timer { 3 } else { 2 }).skip(skip).map(|c| c[0]).collect();
        println!("  ms per frame     mean     max");
        println!("  GPU (query)    {}", stat(rest.iter().filter_map(|s| s.query).collect()));
        println!("  GPU done after {}", stat(rest.iter().map(|s| s.fence).collect()));
        println!("  glFinish       {}", stat(rest.iter().map(|s| s.finish).collect()));
        println!("  CPU (frame())  {}", stat(cpu_rest));
        println!("  (each frame renders 2-3 times, one per measurement; the patch's time runs on)");
        if timer {
            // the query's own cost: frame + glFinish, alternating without and with a query around the frame
            let (mut without, mut with) = (vec![], vec![]);
            for k in 0..frames * 2 {
                let id = unsafe {
                    (g.Finish)();
                    let mut id = 0;
                    (q.gen)(1, &mut id);
                    id
                };
                let t = Instant::now();
                let timed = k % 2 == 1;
                unsafe {
                    if timed {
                        (q.begin)(TIME_ELAPSED, id);
                    }
                    e.frame(CLOCK_BASE + t0.elapsed().as_secs_f64());
                    if timed {
                        (q.end)(TIME_ELAPSED);
                    }
                    (g.Finish)();
                }
                let ms = t.elapsed().as_secs_f64() * 1000.0;
                unsafe { (q.del)(1, &id) };
                if k >= 2 * skip as i32 {
                    if timed { with.push(ms) } else { without.push(ms) }
                }
            }
            let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
            println!("  a timer query around a frame costs {:+.3} ms (frame + glFinish {:.3} without, {:.3} with)", mean(&with) - mean(&without), mean(&without), mean(&with));
            println!("  (the switcher times one frame in 8 per source and ME, so a third or less of that, on average)");
        }
    }
    unsafe { (g.DeleteProgram)(prog) };
    Ok(())
}
