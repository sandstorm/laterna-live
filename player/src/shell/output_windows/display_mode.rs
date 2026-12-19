//! An output window's display against the show: checked every second, its refresh rate set when asked, switched when
//! the ME's frame rate changes (macOS; elsewhere the system's settings decide).

use laterna_core::FrameRate;

use super::me_output_window::{MeOutputWindow, OutputWindowSettings};

impl MeOutputWindow {
    /// Does the display of the fullscreen window fit the show? The control page and the log say what is wrong.
    #[cfg(target_os = "macos")]
    pub(super) fn check_display(&self) {
        use winit::platform::macos::MonitorHandleExtMacOS;
        let Some(o) = self.visible() else { return };
        let id = o.window.fullscreen().and(o.window.current_monitor()).map(|m| m.native_id());
        let advice = id.and_then(|id| crate::display::check(id, crate::display::wanted_size(self.size), self.frame_rate));
        if o.surface.set_advice(advice.clone()) {
            log::info!("{}: output display: {}", self.name, advice.unwrap_or("fits the show".into()));
        }
    }

    /// The display the shown window is on set to `fps`.
    #[cfg(target_os = "macos")]
    pub(super) fn set_display_rate(&mut self, fps: FrameRate) {
        use winit::platform::macos::MonitorHandleExtMacOS;
        let Some(o) = self.native.as_mut().filter(|o| o.visible) else { return };
        let Some(m) = o.window.current_monitor() else { return };
        match crate::display::set_rate(m.native_id(), fps) {
            Ok(s) => {
                o.switched = Some(match o.switched.take() {
                    Some(old) => s.after(old),
                    None => s,
                });
                log::info!("{}: output display set to {} fps", self.name, fps);
            }
            Err(e) => log::warn!("{}: output display: {}", self.name, e),
        }
    }
    #[cfg(not(target_os = "macos"))]
    pub(super) fn set_display_rate(&mut self, _: FrameRate) {
        log::info!("the display's refresh rate is set in the system's settings here");
    }

    /// The ME runs at `fps` from now on: the display its window is fullscreen on is switched to fit.
    pub(super) fn set_frame_rate(&mut self, fps: FrameRate, settings: OutputWindowSettings) {
        self.frame_rate = fps;
        #[cfg(target_os = "macos")]
        if let Some(o) = self.native.as_mut().filter(|o| o.visible && !settings.keep_display_mode) {
            use winit::platform::macos::MonitorHandleExtMacOS;
            let Some(m) = o.window.fullscreen().and(o.window.current_monitor()) else { return };
            match crate::display::switch(m.native_id(), crate::display::wanted_size(self.size), fps) {
                Ok(Some(s)) => {
                    o.switched = Some(match o.switched.take() {
                        Some(old) => s.after(old),
                        None => s,
                    });
                    log::info!("{}: output display switched for {} fps", self.name, fps);
                }
                Ok(None) => {}
                Err(e) => log::warn!("{}: output display: {}", self.name, e),
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = settings;
    }
}
