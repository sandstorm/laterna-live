//! The switcher's `Windows` port: its output window requests, carried to the main thread over a channel, and the
//! refresh rates it reads back.

use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;

use laterna_core::api::command::{IdentifyRequest, WindowCommand, WindowPlace};
use laterna_core::ports::Windows;
use laterna_core::show::settings::AlwaysOnTop;
use laterna_core::FrameRate;
use parking_lot::Mutex;

/// What the switcher requests of the windows. `usize` is the ME.
pub(super) enum OutputWindowRequest {
    /// open, hide or fullscreen an ME's output window
    Window(usize, WindowCommand),
    Multiview(MultiviewRequest),
    /// set the refresh rate of the display an ME's output window is on
    DisplayRate(usize, FrameRate),
    /// the ME runs at this frame rate from now on: its fullscreen display is switched to fit
    FrameRate(usize, FrameRate),
}

/// What the switcher requests of the multiview's window.
pub(in crate::shell) enum MultiviewRequest {
    /// open at this place, or hidden
    Show { open: bool, place: WindowPlace },
    /// the test image for the next moment (None: the multiview again)
    Identify(Option<IdentifyRequest>),
    /// above other windows while it floats, or not
    AlwaysOnTop(AlwaysOnTop),
}

/// For each ME, the refresh rate in Hz of the display its output window is on (0: no window shown). The main thread
/// writes it every frame (`OutputWindows::track`); the switcher reads it through the port.
#[derive(Clone, Default)]
pub(super) struct RefreshRates(Arc<Mutex<Vec<f64>>>);

impl RefreshRates {
    pub(super) fn set(&self, hz: Vec<f64>) {
        *self.0.lock() = hz;
    }
    fn get(&self, me: usize) -> f64 {
        self.0.lock().get(me).copied().unwrap_or(0.0)
    }
}

/// The main thread's end of `OutputWindowsPort`.
pub(in crate::shell) struct PortEnd {
    /// the switcher's requests, in the order sent; `OutputWindows::follow` carries them out
    pub(super) requests: Receiver<OutputWindowRequest>,
    /// what the switcher reads back; `OutputWindows::track` writes them every frame
    pub(super) refresh_rates: RefreshRates,
}

/// The `Windows` port the switcher is started with: every request becomes an `OutputWindowRequest` on the channel.
pub(in crate::shell) struct OutputWindowsPort {
    requests: Mutex<Sender<OutputWindowRequest>>,
    refresh_rates: RefreshRates,
}

impl OutputWindowsPort {
    /// The port, for the switcher, and its end on the main thread.
    pub(in crate::shell) fn new() -> (Arc<OutputWindowsPort>, PortEnd) {
        let (tx, rx) = std::sync::mpsc::channel();
        let refresh_rates = RefreshRates::default();
        (Arc::new(OutputWindowsPort { requests: Mutex::new(tx), refresh_rates: refresh_rates.clone() }), PortEnd { requests: rx, refresh_rates })
    }

    fn request(&self, r: OutputWindowRequest) {
        let _ = self.requests.lock().send(r);
    }
}

impl Windows for OutputWindowsPort {
    fn window(&self, me: usize, w: WindowCommand) {
        self.request(OutputWindowRequest::Window(me, w));
    }
    fn multiview(&self, open: bool, place: WindowPlace) {
        self.request(OutputWindowRequest::Multiview(MultiviewRequest::Show { open, place }));
    }
    fn identify_multiview(&self, asked: Option<IdentifyRequest>) {
        self.request(OutputWindowRequest::Multiview(MultiviewRequest::Identify(asked)));
    }
    fn always_on_top(&self, on_top: AlwaysOnTop) {
        self.request(OutputWindowRequest::Multiview(MultiviewRequest::AlwaysOnTop(on_top)));
    }
    fn display_rate(&self, me: usize, fps: FrameRate) {
        self.request(OutputWindowRequest::DisplayRate(me, fps));
    }
    fn frame_rate(&self, me: usize, fps: FrameRate) {
        self.request(OutputWindowRequest::FrameRate(me, fps));
    }
    fn refresh_hz(&self, me: usize) -> f64 {
        self.refresh_rates.get(me)
    }
}
