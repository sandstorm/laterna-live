//! How long another thread's GL waits while this one compiles a shader: `cargo run --release --example compile-stall`.
//! For each step (compile, link, first draw), what it takes and the longest the other thread waited meanwhile; the status
//! asked for at once, or only when the driver says it is done (KHR_parallel_shader_compile).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_base_gl::{self as gl, OffscreenGlContext, RenderTarget};

const COMPLETION_STATUS: u32 = 0x91B1;
const VERT: &str = "#version 300 es\nvoid main() { vec2 p = vec2(gl_VertexID == 1 ? 3.0 : -1.0, gl_VertexID == 2 ? 3.0 : -1.0); gl_Position = vec4(p, 0.0, 1.0); }";

/// A shader the driver has not seen (`seed`), long enough to take a while.
fn fragment(seed: u128) -> String {
    let parts: String = (0..150).map(|k| format!("float f{k}(vec2 p) {{ float s = {}.{seed:05}; for (int i = 0; i < 6; i++) {{ p = mat2(cos(s), sin(s), -sin(s), cos(s)) * p * 1.{k} + s; s += sin(p.x * {k}.3) * cos(p.y + s); }} return s; }}\n", k + 1)).collect();
    let sum: String = (0..150).map(|k| format!("+ f{k}(p)")).collect();
    format!("#version 300 es\nprecision highp float;\nout vec4 color;\n{parts}void main() {{ vec2 p = gl_FragCoord.xy * 0.01; color = vec4(fract(0.0 {sum}), 0.0, 0.0, 1.0); }}")
}

fn main() -> Result<(), String> {
    let ctx = OffscreenGlContext::new(256, 256)?;
    println!("{}", ctx.gl.string(gl::RENDERER));
    println!("parallel compile: {}", ctx.gl.string(0x1F03).contains("parallel_shader_compile"));
    let (stop, longest) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU64::new(0)));
    let group = ctx.share_group();
    let (st, lo) = (stop.clone(), longest.clone());
    let other = std::thread::spawn(move || {
        let ctx = OffscreenGlContext::new_shared(&group, 256, 256).unwrap();
        let g = &ctx.gl;
        let target = RenderTarget::new(g, 256, 256).unwrap();
        while !st.load(Relaxed) {
            let began = Instant::now();
            unsafe {
                (g.BindFramebuffer)(gl::FRAMEBUFFER, target.fbo);
                (g.ClearColor)(0.5, 0.0, 0.0, 1.0);
                (g.Clear)(gl::COLOR_BUFFER_BIT);
                let fence = (g.FenceSync)(gl::SYNC_GPU_COMMANDS_COMPLETE, 0);
                (g.Flush)();
                (g.DeleteSync)(fence);
            }
            lo.fetch_max(began.elapsed().as_micros() as u64, Relaxed);
            std::thread::sleep(Duration::from_millis(1));
        }
    });
    std::thread::sleep(Duration::from_millis(300));
    let g = &ctx.gl;
    let step = |name: &str, what: &dyn Fn()| {
        longest.store(0, Relaxed);
        let began = Instant::now();
        what();
        let took = began.elapsed();
        std::thread::sleep(Duration::from_millis(30));
        println!("  {name:<10} {:7.1} ms, the other waited {:6.1} ms", took.as_secs_f64() * 1000.0, longest.load(Relaxed) as f64 / 1000.0);
    };
    for (polls, warm, round) in [(false, false, 1), (true, false, 1), (true, true, 1), (false, false, 2), (true, false, 2), (true, true, 2)] {
        println!("{}{} ({round})", if polls { "asked when done" } else { "asked at once" }, if warm { ", drawn before in a context of its own" } else { "" });
        // (in the digits a float keeps: else the system has the shader already)
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_micros() % 100_000;
        if warm {
            step("apart", &|| {
                std::thread::scope(|s| {
                    s.spawn(|| {
                        let apart = OffscreenGlContext::new(256, 256).unwrap();
                        let g = &apart.gl;
                        unsafe {
                            (g.UseProgram)(g.program(VERT, &fragment(seed)).unwrap());
                            (g.DrawArrays)(gl::TRIANGLES, 0, 3);
                            (g.Finish)();
                        }
                        apart.destroy();
                    });
                });
            });
        }
        let source = std::ffi::CString::new(fragment(seed)).unwrap();
        let vert = std::ffi::CString::new(VERT).unwrap();
        unsafe {
            let (v, f, p) = ((g.CreateShader)(gl::VERTEX_SHADER), (g.CreateShader)(gl::FRAGMENT_SHADER), (g.CreateProgram)());
            let done = |ask: &dyn Fn(u32) -> i32, what: u32| {
                while polls && ask(COMPLETION_STATUS) == 0 {
                    std::thread::sleep(Duration::from_millis(1));
                }
                assert_eq!(ask(what), 1);
            };
            step("compile", &|| {
                (g.ShaderSource)(v, 1, &vert.as_ptr(), std::ptr::null());
                (g.CompileShader)(v);
                (g.ShaderSource)(f, 1, &source.as_ptr(), std::ptr::null());
                (g.CompileShader)(f);
                done(&|q| { let mut o = 0; (g.GetShaderiv)(f, q, &mut o); o }, gl::COMPILE_STATUS);
            });
            step("link", &|| {
                (g.AttachShader)(p, v);
                (g.AttachShader)(p, f);
                (g.LinkProgram)(p);
                done(&|q| { let mut o = 0; (g.GetProgramiv)(p, q, &mut o); o }, gl::LINK_STATUS);
            });
            step("first draw", &|| {
                (g.UseProgram)(p);
                (g.Viewport)(0, 0, 256, 256);
                (g.DrawArrays)(gl::TRIANGLES, 0, 3);
                (g.Flush)();
            });
            step("second", &|| {
                (g.DrawArrays)(gl::TRIANGLES, 0, 3);
                (g.Flush)();
            });
        }
    }
    stop.store(true, Relaxed);
    let _ = other.join();
    Ok(())
}
