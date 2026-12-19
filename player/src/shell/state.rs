//! `Shell`: the main thread's state while a show runs.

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

/// The main thread's part of a running show.
pub(super) struct Shell {
    pub(super) opts: Options,
    /// taken by `start`
    pub(super) start: Option<Start>,
    pub(super) handle: Option<Handle>,
    pub(super) running: Option<Running>,
    /// what runs beside the switcher: control surfaces, the sound input, thumbnails
    pub(super) workers: Workers,
    /// the switcher's asks of the windows, and the refresh rates it reads (`WindowPort`)
    pub(super) asks: Receiver<Ask>,
    pub(super) port: Option<Arc<WindowPort>>,
    pub(super) hz: Arc<Mutex<Vec<f64>>>,
    /// per ME: the scene under the keys' cursor
    pub(super) cursor: Vec<Option<String>>,
    pub(super) script: Vec<(f64, String)>,
    pub(super) pending: Vec<KeyAction>,
    /// http://127.0.0.1:<port> and the PIN, for E
    pub(super) local_web: Option<(String, String)>,
    pub(super) ctrl: bool,
    pub(super) quit_armed: Option<Instant>,
    pub(super) quit: bool,
    /// quit and start again
    pub(super) restart: bool,
    pub(super) closed: bool,
    /// (ME, open, fullscreen) at the next chance (needs the event loop)
    pub(super) want_output: Vec<(usize, bool, bool)>,
    /// the displays connected, as last told to the switcher
    pub(super) displays: Vec<String>,
    pub(super) started: Instant,
    /// the multiview's next frame (it is drawn at MULTIVIEW_FPS, without waiting for the display: a swap that
    /// waits holds ANGLE's lock and would stall the MEs)
    pub(super) next_mv: Instant,
    pub(super) next_displays: Instant,
    /// when the output windows' displays are looked at again (`check_displays`)
    #[cfg(target_os = "macos")]
    pub(super) next_check: Instant,
    pub(super) snaps: usize,
    /// P: taken in the next frame (with the GL turn)
    pub(super) snap_pending: bool,
    pub(super) error: Option<String>,
    /// the multiview window failed: when it is tried again
    pub(super) mv_down: Option<Instant>,
}

impl Shell {
    /// Before the switcher starts (`start`); `--no-window`: no window port, the switcher gets none.
    pub(super) fn new(mut opts: Options, start: Start) -> Shell {
        let script = std::mem::take(&mut opts.script);
        let (asks_tx, asks) = std::sync::mpsc::channel();
        let hz: Arc<Mutex<Vec<f64>>> = Default::default();
        let port = (!opts.no_window).then(|| Arc::new(WindowPort { asks: Mutex::new(asks_tx), hz: hz.clone() }));
        Shell {
            opts,
            start: Some(start),
            handle: None,
            running: None,
            workers: Workers::default(),
            asks,
            port,
            hz,
            cursor: vec![],
            script,
            pending: vec![],
            local_web: None,
            ctrl: false,
            quit_armed: None,
            quit: false,
            restart: false,
            closed: false,
            want_output: vec![],
            displays: vec![],
            started: Instant::now(),
            next_mv: Instant::now(),
            next_displays: Instant::now(),
            #[cfg(target_os = "macos")]
            next_check: Instant::now(),
            snaps: 0,
            snap_pending: false,
            error: None,
            mv_down: None,
        }
    }

    pub(super) fn send(&self, command: Command) {
        if let Some(handle) = &self.handle {
            handle.send(command);
        }
    }
}
