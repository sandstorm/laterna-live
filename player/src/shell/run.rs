//! Running a show until it quits: winit's event loop (events.rs), or with `--headless` a loop paced at the frame rate;
//! then closing, the outputs above all.

use std::time::Instant;

use laterna_base_gl::OffscreenGlContext;
use laterna_core::show::settings::WindowMode;
use laterna_switcher::clock::FrameTime;
use winit::event_loop::ControlFlow;

use super::live::Live;
use super::options::{Options, Start};
use super::Shell;

pub fn run(opts: Options, start: Start) -> Result<(), String> {
    crate::stop::install();
    let headless = opts.window_mode == WindowMode::Headless;
    let mut shell = Shell::new(opts, start);
    let result = if headless {
        shell.run_headless();
        Ok(())
    } else {
        let event_loop = crate::window::event_loop()?;
        event_loop.set_control_flow(ControlFlow::Poll);
        event_loop.run_app(&mut shell).map_err(|e| e.to_string())
    };
    shell.close();
    result?;
    shell.result()
}

impl Shell {
    fn run_headless(&mut self) {
        self.start(|start, options| Live::start(start, options, OffscreenGlContext::new(16, 16)?, None, None));
        let rate = self.options().frame_rate;
        let start = Instant::now();
        for k in 1.. {
            self.frame();
            if self.quit_requested() {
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
    }
}
