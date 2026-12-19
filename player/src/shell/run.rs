//! Running a show until it quits: winit's event loop (events.rs), or with `--headless` a loop paced at the frame rate; then
//! closing, the outputs above all.

use std::time::{Duration, Instant};

use laterna_base_gl::{self as gl, OffscreenGlContext};
use laterna_core::show::settings::WindowMode;
use laterna_switcher::clock::FrameTime;
use winit::event_loop::ControlFlow;

use super::options::{Options, Start};
use super::Shell;
use crate::surfaces::Workers;

/// How long quitting may take before the process ends anyway (longer than the sources' own wait).
const QUIT_WAIT: Duration = Duration::from_secs(20);

pub fn run(opts: Options, start: Start) -> Result<(), String> {
    crate::stop::install();
    let headless = opts.window_mode == WindowMode::Headless;
    let mut shell = Shell::new(opts, start);
    if headless {
        let result = shell.run_headless();
        shell.close();
        return result.and(shell.quitting.error.map_or(Ok(()), Err));
    }
    let event_loop = crate::window::event_loop()?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let result = event_loop.run_app(&mut shell).map_err(|e| e.to_string());
    shell.close();
    result?;
    shell.quitting.error.map_or(Ok(()), Err)
}

impl Shell {
    fn run_headless(&mut self) -> Result<(), String> {
        let gl = OffscreenGlContext::new(16, 16)?;
        self.start(gl, None, None)?;
        let rate = self.opts.frame_rate;
        let start = Instant::now();
        for k in 1.. {
            self.step();
            if self.quitting.quit {
                break;
            }
            #[cfg(all(target_os = "macos", feature = "syphon"))]
            laterna_io_syphon::pump(0.0);
            let next = FrameTime::new(k, rate).since_zero();
            let now = start.elapsed();
            if next > now {
                std::thread::sleep(next - now);
            }
        }
        Ok(())
    }

    /// Lets go of everything, the outputs above all; a second call does nothing.
    pub(super) fn close(&mut self) {
        if std::mem::replace(&mut self.quitting.closed, true) {
            return;
        }
        // the workers in reverse order: the controller goes dark, the sound input stops
        self.workers = Workers::default();
        if let Some(r) = &self.running {
            let renderer = {
                let _turn = r.gl.turn();
                r.gl.gl.string(gl::RENDERER)
            };
            if let Some(t) = r.switcher.measure_report(&renderer) {
                println!("\n{}", t);
                if let Some(f) = &self.opts.measure_out {
                    let dir = f.parent().filter(|d| !d.as_os_str().is_empty());
                    match dir.map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(f, &t)) {
                        Ok(()) => println!("written to {}", f.display()),
                        Err(e) => println!("{}: {}", f.display(), e),
                    }
                }
            }
        }
        // a stuck patch can hold the GL turn all of this waits for
        let _ = std::thread::Builder::new().name("quit".into()).spawn(|| {
            std::thread::sleep(QUIT_WAIT);
            eprintln!("quit: something hangs, ending anyway");
            crate::restart::start_again_if_asked();
            std::process::exit(1);
        });
        // the switcher ends: the state is written, the MEs close their outputs
        self.running = None;
    }
}
