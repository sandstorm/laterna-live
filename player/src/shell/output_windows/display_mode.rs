//! A window's display against the show: checked every second, its refresh rate set when asked, switched to the mode that
//! fits what an ME's window on it shows (macOS; elsewhere the system's settings decide).

#[cfg(target_os = "macos")]
use laterna_core::ports::WindowUse;
use laterna_core::ports::ShownWindow;
use laterna_core::FrameRate;
use winit::monitor::MonitorHandle;

use super::open_window::{OpenWindow, WindowSettings};

impl OpenWindow {
    /// Does the display the window fills fit the show? The control page and the log say what is wrong.
    #[cfg(target_os = "macos")]
    pub(super) fn check_display(&self) {
        use winit::platform::macos::MonitorHandleExtMacOS;
        if !self.visible || self.shown.shows == WindowUse::Multiview {
            return;
        }
        let id = self.window.fullscreen().and(self.window.current_monitor()).map(|m| m.native_id());
        let advice = id.and_then(|id| crate::display::check(id, crate::display::wanted_size(self.shown.size), self.shown.frame_rate));
        if self.presented.set_advice(advice.clone()) {
            log::info!("{}: display: {}", self.shown.title, advice.unwrap_or("fits the show".into()));
        }
    }

    /// The display the window is on set to `fps`.
    #[cfg(target_os = "macos")]
    pub(super) fn set_display_rate(&mut self, fps: FrameRate) {
        use winit::platform::macos::MonitorHandleExtMacOS;
        let Some(monitor) = self.window.current_monitor() else { return };
        match crate::display::set_rate(monitor.native_id(), fps) {
            Ok(switched) => {
                self.keep_switched(switched);
                log::info!("{}: display set to {} fps", self.shown.title, fps);
            }
            Err(e) => log::warn!("{}: display: {}", self.shown.title, e),
        }
    }
    #[cfg(not(target_os = "macos"))]
    pub(super) fn set_display_rate(&mut self, _: FrameRate) {
        log::info!("the display's refresh rate is set in the system's settings here");
    }

    /// The mode the display had before the first switch is the one it gets back.
    #[cfg(target_os = "macos")]
    fn keep_switched(&mut self, switched: crate::display::Switched) {
        self.switched = Some(match self.switched.take() {
            Some(before) => switched.after(before),
            None => switched,
        });
    }

    /// The window fills a display that was switched for it: leaving it gives the display its mode back.
    pub(super) fn has_switched(&self) -> bool {
        #[cfg(target_os = "macos")]
        return self.switched.is_some();
        #[cfg(not(target_os = "macos"))]
        false
    }

    /// The display the window fills is switched to fit what it shows.
    pub(super) fn switch_display(&mut self, settings: WindowSettings) {
        #[cfg(target_os = "macos")]
        {
            use winit::platform::macos::MonitorHandleExtMacOS;
            let Some(id) = self.filled.as_ref().map(MonitorHandleExtMacOS::native_id) else { return };
            if !settings.keep_display_mode && self.shown.shows == WindowUse::Program {
                match crate::display::switch(id, crate::display::wanted_size(self.shown.size), self.shown.frame_rate) {
                    Ok(Some(switched)) => self.keep_switched(switched),
                    Ok(None) => {}
                    Err(e) => log::warn!("{}: display: {}", self.shown.title, e),
                }
            }
            if let Some(mode) = crate::display::current(id) {
                log::info!("{}: display {}{}", self.shown.title, mode, if self.has_switched() { " (switched for the show)" } else { "" });
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = settings;
    }
}

/// Showing `shown` full screen on `display` would switch its mode.
pub(super) fn would_switch(shown: &ShownWindow, display: &MonitorHandle, settings: WindowSettings) -> bool {
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::MonitorHandleExtMacOS;
        let fits = shown.shows == WindowUse::Program && !settings.keep_display_mode;
        fits && crate::display::would_switch(display.native_id(), crate::display::wanted_size(shown.size), shown.frame_rate)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (shown, display, settings);
        false
    }
}
