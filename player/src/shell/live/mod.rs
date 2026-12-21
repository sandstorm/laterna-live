//! `Live`: the main thread while the switcher runs. Its parts each keep their own state; a round calls them in
//! order (`frame`): the keys become commands, the windows follow the switcher. Nothing is drawn here.
//! Starting is start.rs, the windows' events window_events.rs.

mod start;
mod window_events;

use std::path::Path;
use std::time::{Duration, Instant};

use laterna_base_gl::{self as gl, OffscreenGlContext};
use laterna_switcher::switcher::Switcher;
use winit::event_loop::ActiveEventLoop;

use super::keyboard::Keyboard;
use super::output_windows::OutputWindows;
use super::quit::Quit;
use super::screenshots::Screenshots;
use crate::surfaces::{WebUiAddress, Workers};

/// How long quitting may take before the process ends anyway (longer than the sources' own wait).
const QUIT_WAIT: Duration = Duration::from_secs(20);

/// The main thread's rounds with windows: how often the keys and the windows' sizes are looked at.
const ROUND: Duration = Duration::from_micros(16_667);

/// The running show on the main thread. Field order = drop order: the workers, the switcher (its threads end and free
/// their GL objects), the windows, the context.
pub(in crate::shell) struct Live {
    /// The helpers beside the switcher: control surfaces, the sound input, thumbnails. Dropped first, in reverse
    /// order (the controller goes dark, the sound input stops).
    workers: Workers,
    /// The switcher: its threads, its handle (commands in, snapshots out), its MEs.
    switcher: Switcher,
    /// The show's windows. `None` with `--headless`.
    output_windows: Option<OutputWindows>,
    /// The GL context the threads that draw share their objects with; the windows' surfaces are made with it.
    gl: OffscreenGlContext,
    /// The keys pressed in the windows.
    keyboard: Keyboard,
    screenshots: Screenshots,
    /// The Web UI on this machine, where E opens the editor. `None` when the Web UI is off.
    web_ui: Option<WebUiAddress>,
    /// When the switcher started. `--seconds` counts from here.
    started_at: Instant,
    /// With windows: when the next round is due.
    next_round: Instant,
}

impl Live {
    /// One round of the main thread: the switcher's news, the keys, the windows' sizes.
    pub(in crate::shell) fn frame(&mut self, quit: &mut Quit) {
        self.switcher.alive();
        quit.follow(self.switcher.ending());
        if quit.due(self.started_at) {
            return;
        }
        let handle = self.switcher.handle();
        let keys = self.keyboard.take(&handle.snapshot());
        keys.commands.into_iter().for_each(|c| handle.send(c));
        if keys.quit {
            quit.request();
        }
        if let Some(scene) = keys.edit {
            self.edit(&scene);
        }
        if let Some(w) = &self.output_windows {
            w.track();
        }
        if keys.screenshot {
            self.screenshots.take(|| self.switcher.capture_multiview());
        }
        quit.judge(&handle.snapshot());
    }

    /// Between events (with the event loop): the windows as the switcher wants them, and a round if one is due. Returns
    /// when to wake for the next (`None`: no windows).
    pub(in crate::shell) fn between_frames(&mut self, el: &ActiveEventLoop, quit: &mut Quit) -> Option<Instant> {
        self.output_windows.as_mut()?.follow(&self.switcher, &self.gl, el);
        let now = Instant::now();
        if now >= self.next_round {
            self.next_round = now + ROUND;
            self.frame(quit);
        }
        Some(self.next_round)
    }

    /// Opens scene `id` in the editor, in the browser on this machine.
    fn edit(&self, id: &str) {
        let Some(WebUiAddress { url, pin }) = &self.web_ui else { return log::info!("editor: the web page is off") };
        let url = format!("{}/edit/{}?pin={}", url, id.replace(' ', "%20"), pin);
        let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        match std::process::Command::new(opener).arg(&url).spawn() {
            Ok(_) => log::info!("editor: {}", url),
            Err(e) => log::warn!("{} {}: {}", opener, url, e),
        }
    }

    /// Ends the show: the workers stop, the measuring run's table is printed (and written to `measure_out`), then
    /// the switcher ends (the state is written, the MEs close their outputs) and the windows go.
    pub(in crate::shell) fn close(mut self, measure_out: Option<&Path>) {
        drop(std::mem::take(&mut self.workers));
        let renderer = {
            let _turn = self.gl.turn();
            self.gl.gl.string(gl::RENDERER)
        };
        if let Some(t) = self.switcher.measure_report(&renderer) {
            println!("\n{}", t);
            if let Some(f) = measure_out {
                let dir = f.parent().filter(|d| !d.as_os_str().is_empty());
                match dir.map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(f, &t)) {
                    Ok(()) => println!("written to {}", f.display()),
                    Err(e) => println!("{}: {}", f.display(), e),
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
    }
}
