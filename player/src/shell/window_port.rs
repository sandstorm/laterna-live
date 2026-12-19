//! The `Windows` port: the switcher's asks of the windows, carried to the main thread (`Shell::windows_asked`).

use std::sync::mpsc::Sender;
use std::sync::Arc;

use laterna_core::api::command::WindowCommand;
use laterna_core::ports::Windows;
use laterna_core::FrameRate;
use parking_lot::Mutex;

/// What the switcher asked of the windows.
pub(super) enum Ask {
    Window(usize, WindowCommand),
    OnTop(bool),
    DisplayRate(usize, FrameRate),
    Fps(usize, FrameRate),
}

/// The `Windows` port: asks go to the main thread (`Shell::windows_asked`), which keeps the refresh rates up to date.
pub(super) struct WindowPort {
    pub(super) asks: Mutex<Sender<Ask>>,
    /// per ME: its output window's display's refresh rate, Hz
    pub(super) hz: Arc<Mutex<Vec<f64>>>,
}

impl Windows for WindowPort {
    fn window(&self, me: usize, w: WindowCommand) {
        let _ = self.asks.lock().send(Ask::Window(me, w));
    }
    fn on_top(&self, on: bool) {
        let _ = self.asks.lock().send(Ask::OnTop(on));
    }
    fn display_rate(&self, me: usize, fps: FrameRate) {
        let _ = self.asks.lock().send(Ask::DisplayRate(me, fps));
    }
    fn frame_rate(&self, me: usize, fps: FrameRate) {
        let _ = self.asks.lock().send(Ask::Fps(me, fps));
    }
    fn refresh_hz(&self, me: usize) -> f64 {
        self.hz.lock().get(me).copied().unwrap_or(0.0)
    }
}
