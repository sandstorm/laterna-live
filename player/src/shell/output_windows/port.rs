//! The switcher's `Windows` port: what it asks of the windows, carried to the main thread over a channel, and the refresh
//! rates it reads back.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;

use laterna_core::ports::{ShownWindow, Windows};
use laterna_core::show::routing::output_window::WindowId;
use laterna_core::FrameRate;
use parking_lot::Mutex;

/// What the switcher asks of the windows.
pub(super) enum WindowRequest {
    /// the open windows from now on, all of them
    Show(Vec<ShownWindow>),
    /// set the refresh rate of the display a window is on
    DisplayRate(WindowId, FrameRate),
}

/// The refresh rate in Hz of the display each open window is on. The main thread writes it every round
/// (`OutputWindows::track`); the switcher reads it through the port.
#[derive(Clone, Default)]
pub(super) struct RefreshRates(Arc<Mutex<HashMap<WindowId, f64>>>);

impl RefreshRates {
    pub(super) fn set(&self, hz: HashMap<WindowId, f64>) {
        *self.0.lock() = hz;
    }
    fn get(&self, window: WindowId) -> f64 {
        self.0.lock().get(&window).copied().unwrap_or(0.0)
    }
}

/// The main thread's end of `OutputWindowsPort`.
pub(in crate::shell) struct PortEnd {
    /// what the switcher asked, in order; `OutputWindows::follow` carries it out
    pub(super) requests: Receiver<WindowRequest>,
    /// what the switcher reads back
    pub(super) refresh_rates: RefreshRates,
}

/// The `Windows` port the switcher is started with: every call becomes a `WindowRequest` on the channel.
pub(in crate::shell) struct OutputWindowsPort {
    requests: Mutex<Sender<WindowRequest>>,
    refresh_rates: RefreshRates,
}

impl OutputWindowsPort {
    /// The port, for the switcher, and its end on the main thread.
    pub(in crate::shell) fn new() -> (Arc<OutputWindowsPort>, PortEnd) {
        let (tx, rx) = std::sync::mpsc::channel();
        let refresh_rates = RefreshRates::default();
        (Arc::new(OutputWindowsPort { requests: Mutex::new(tx), refresh_rates: refresh_rates.clone() }), PortEnd { requests: rx, refresh_rates })
    }

    fn request(&self, request: WindowRequest) {
        let _ = self.requests.lock().send(request);
    }
}

impl Windows for OutputWindowsPort {
    fn show(&self, windows: Vec<ShownWindow>) {
        self.request(WindowRequest::Show(windows));
    }
    fn display_rate(&self, window: WindowId, fps: FrameRate) {
        self.request(WindowRequest::DisplayRate(window, fps));
    }
    fn refresh_hz(&self, window: WindowId) -> f64 {
        self.refresh_rates.get(window)
    }
}
