//! `Shell`: the main thread's state while a show runs, in groups by concern.

use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::Instant;

use laterna_core::api::command::Command;
use laterna_core::api::handle::Handle;
use parking_lot::Mutex;

use super::keys::KeyAction;
use super::multiview::Running;
use super::options::{Options, Start};
use super::window_port::{Ask, WindowPort};
use crate::surfaces::Workers;

/// The main thread's part of a running show: the windows, the keys, the multiview, quitting. The switcher itself runs
/// on its own threads; the shell reaches it through `handle` and answers what it asks of the windows.
pub(super) struct Shell {
    /// The command line, as the shell was started with it.
    pub(super) opts: Options,
    /// The switcher's config, the show and the control surfaces, kept here until the switcher is started.
    /// The switcher can only start once the window system is ready (winit calls `resumed`), so they wait here;
    /// `start` moves them out, and from then on this is `None`.
    pub(super) start: Option<Start>,
    /// Talks to the running switcher: sends it commands and reads its latest snapshot. `None` before it started.
    pub(super) handle: Option<Handle>,
    /// Everything that exists only while the show runs: the switcher, the multiview, the GL context and the ME
    /// windows. `None` before the switcher started.
    pub(super) running: Option<Running>,
    /// The helpers that run beside the switcher: control surfaces, the sound input, thumbnails. `close` stops them
    /// in reverse order.
    pub(super) workers: Workers,
    /// The Web UI's local address and PIN, `(http://127.0.0.1:<port>, PIN)`. The E key opens the editor there.
    /// `None` when the Web UI is off.
    pub(super) local_web: Option<(String, String)>,
    /// When the show started. The `--demo` script's times and `--seconds` are counted from here.
    pub(super) started: Instant,
    pub(super) keys: Keys,
    pub(super) output_windows: OutputWindows,
    pub(super) displays: Displays,
    pub(super) multiview: MultiviewState,
    pub(super) quitting: Quitting,
}

/// The keyboard and `--demo` scripts.
#[derive(Default)]
pub(super) struct Keys {
    /// Whether Ctrl (or Cmd) is held down right now.
    pub(super) ctrl: bool,
    /// For each ME, the scene the arrow keys have moved to. `None` means the first scene.
    pub(super) cursor: Vec<Option<String>>,
    /// Keys pressed in the windows that are not handled yet. `step` handles them at the start of the next frame.
    pub(super) pending: Vec<KeyAction>,
    /// The rest of the `--demo` script: `(seconds after start, key)`, in time order. Each key is removed once pressed.
    pub(super) script: Vec<(f64, String)>,
    /// When Q was pressed. Quitting needs Q twice within 2 seconds; any other key clears this.
    pub(super) quit_armed: Option<Instant>,
    /// P was pressed: the next multiview frame is saved as a PNG. (It waits for `draw`, which has the GPU then.)
    pub(super) snap: bool,
}

/// The ME output windows: what the switcher asks of them, and the refresh rates it reads back.
pub(super) struct OutputWindows {
    /// What the switcher asks of the windows (open, fullscreen, on top, refresh rates). It arrives through `port`
    /// and is handled here on the main thread, because only the main thread may create windows.
    pub(super) asks: Receiver<Ask>,
    /// The switcher's way to reach the windows (its `Windows` port). `None` with `--no-window`.
    pub(super) port: Option<Arc<WindowPort>>,
    /// For each ME, the refresh rate in Hz of the display its output window is on (0: no window shown). `draw`
    /// updates it every frame; the switcher reads it through `port`.
    pub(super) hz: Arc<Mutex<Vec<f64>>>,
    /// Output windows to open or hide. They wait here until `windows_asked` runs, because creating a window needs
    /// the event loop, and only that function has it.
    pub(super) wishes: Vec<WindowWish>,
}

/// One output window to open or hide (`OutputWindows::wishes`).
pub(super) struct WindowWish {
    pub(super) me: usize,
    pub(super) open: bool,
    pub(super) fullscreen: bool,
}

impl WindowWish {
    /// The ME's output window hidden.
    pub(super) fn hide(me: usize) -> WindowWish {
        WindowWish { me, open: false, fullscreen: false }
    }
}

/// The displays connected, told to the switcher when they change.
pub(super) struct Displays {
    /// The displays as last sent to the switcher (Setup lists them).
    pub(super) told: Vec<String>,
    /// When to look for connected displays again (once a second).
    pub(super) next_listing: Instant,
    /// When to check the output windows' displays again (mode and refresh rate, `check_displays`).
    #[cfg(target_os = "macos")]
    pub(super) next_check: Instant,
}

/// The multiview window's pace and health.
pub(super) struct MultiviewState {
    /// When to draw the next multiview frame. It is drawn at MULTIVIEW_FPS on its own timer, not in step with the
    /// display: waiting for the display would hold ANGLE's lock and stall the MEs.
    pub(super) next_frame: Instant,
    /// The multiview window failed to show a frame; try again at this moment. The MEs keep running meanwhile.
    pub(super) down_until: Option<Instant>,
    /// How many PNGs were saved so far (P, or "snap" in a script); numbers the next file.
    pub(super) snaps: usize,
}

/// Quitting, restarting, and how the run ends.
#[derive(Default)]
pub(super) struct Quitting {
    /// Stop the main loop after this frame.
    pub(super) quit: bool,
    /// After quitting, start the process again (when the number of MEs changed, or on the R key).
    pub(super) restart: bool,
    /// `close` has already run, so a second call does nothing.
    pub(super) closed: bool,
    /// Why the run failed (in a test run: an ME stopped, or an output stayed down). The process exits with this error.
    pub(super) error: Option<String>,
}

impl Shell {
    /// Before the switcher starts (`start`); `--no-window`: no window port, the switcher gets none.
    pub(super) fn new(mut opts: Options, start: Start) -> Shell {
        let script = std::mem::take(&mut opts.script);
        let (asks_tx, asks) = std::sync::mpsc::channel();
        let hz: Arc<Mutex<Vec<f64>>> = Default::default();
        let port = (!opts.no_window).then(|| Arc::new(WindowPort { asks: Mutex::new(asks_tx), hz: hz.clone() }));
        let now = Instant::now();
        Shell {
            opts,
            start: Some(start),
            handle: None,
            running: None,
            workers: Workers::default(),
            local_web: None,
            started: now,
            keys: Keys { script, ..Keys::default() },
            output_windows: OutputWindows { asks, port, hz, wishes: vec![] },
            displays: Displays {
                told: vec![],
                next_listing: now,
                #[cfg(target_os = "macos")]
                next_check: now,
            },
            multiview: MultiviewState { next_frame: now, down_until: None, snaps: 0 },
            quitting: Quitting::default(),
        }
    }

    pub(super) fn send(&self, command: Command) {
        if let Some(handle) = &self.handle {
            handle.send(command);
        }
    }
}
