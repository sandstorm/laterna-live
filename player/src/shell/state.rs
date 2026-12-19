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
    /// What `start` starts the switcher with; it takes it, so this is `None` once the show runs.
    pub(super) start: Option<Start>,
    /// Commands to the switcher, its snapshot back; `None` until `start`.
    pub(super) handle: Option<Handle>,
    /// The switcher, the multiview, the GL context and the ME windows; `None` until `start`.
    pub(super) running: Option<Running>,
    /// What runs beside the switcher: control surfaces, the sound input, thumbnails; dropped in reverse order by
    /// `close`.
    pub(super) workers: Workers,
    /// The Web UI on this machine, `(http://127.0.0.1:<port>, PIN)`, for the editor key (E); `None`: it is off.
    pub(super) local_web: Option<(String, String)>,
    /// When the show started: `--demo` script times and `--seconds` count from here.
    pub(super) started: Instant,
    pub(super) keys: Keys,
    pub(super) output_windows: OutputWindows,
    pub(super) displays: Displays,
    pub(super) multiview: MultiviewState,
    pub(super) ending: Quitting,
}

/// The keyboard and `--demo` scripts.
#[derive(Default)]
pub(super) struct Keys {
    /// Ctrl (or Cmd) is held: the window keys read it.
    pub(super) ctrl: bool,
    /// Per ME, the scene the arrow keys stand on; `None`: the first scene.
    pub(super) cursor: Vec<Option<String>>,
    /// Keys from the windows, carried out in the next `step` (with the snapshot of that frame).
    pub(super) pending: Vec<KeyAction>,
    /// `--demo`: `(seconds after start, key)` still to come, in time order; removed as they are pressed.
    pub(super) script: Vec<(f64, String)>,
    /// Q was pressed once at this moment: a second Q within 2 seconds quits, any other key disarms.
    pub(super) quit_armed: Option<Instant>,
    /// P was pressed: the next frame's multiview is written to a PNG (reading it needs the GL turn of `draw`).
    pub(super) snap: bool,
}

/// The ME output windows: what the switcher asks of them, and the refresh rates it reads back.
pub(super) struct OutputWindows {
    /// The switcher's asks (open, fullscreen, on top, rates), sent through `port`; carried out on the main thread,
    /// where winit lets windows be made.
    pub(super) asks: Receiver<Ask>,
    /// The switcher's `Windows` port; `None` with `--no-window` (the switcher then gets none).
    pub(super) port: Option<Arc<WindowPort>>,
    /// Per ME, its output window's display refresh in Hz (0: none shown); written each frame by `draw`, read by the
    /// switcher through `port`.
    pub(super) hz: Arc<Mutex<Vec<f64>>>,
    /// Windows to open or hide at the next chance: making a window needs the event loop, which `windows_asked` has.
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
    /// As last told to the switcher (Setup shows them).
    pub(super) told: Vec<String>,
    /// When the displays are listed again (once a second).
    pub(super) next_listing: Instant,
    /// When the output windows' displays are checked again (macOS: mode and refresh, `check_displays`).
    #[cfg(target_os = "macos")]
    pub(super) next_check: Instant,
}

/// The multiview window's pace and health.
pub(super) struct MultiviewState {
    /// When its next frame is drawn: at MULTIVIEW_FPS, without waiting for the display (a swap that waits holds
    /// ANGLE's lock and would stall the MEs).
    pub(super) next_frame: Instant,
    /// Its window failed to present: not tried again before this moment (the MEs go on meanwhile).
    pub(super) down_until: Option<Instant>,
    /// PNGs written so far (P, a script's "snap"): the next file's number.
    pub(super) snaps: usize,
}

/// Quitting, restarting, and how the run ends.
#[derive(Default)]
pub(super) struct Quitting {
    /// The main loop ends after this frame.
    pub(super) quit: bool,
    /// Quit, then start the process again (another number of MEs, the R key).
    pub(super) restart: bool,
    /// `close` ran: everything is let go; a second call does nothing.
    pub(super) closed: bool,
    /// Why the run failed (a test run: an ME stopped, an output stayed down); the process exits with it.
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
            ending: Quitting::default(),
        }
    }

    pub(super) fn send(&self, command: Command) {
        if let Some(handle) = &self.handle {
            handle.send(command);
        }
    }
}
