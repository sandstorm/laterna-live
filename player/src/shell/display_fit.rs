//! The output windows' displays against the show: checked every second, their refresh rate set when asked, switched
//! when an ME's frame rate changes (macOS; elsewhere the system's settings decide).

#[cfg(target_os = "macos")]
use std::time::{Duration, Instant};

use laterna_core::FrameRate;

use super::Shell;

impl Shell {
    /// Every second: do the fullscreen outputs' displays fit the show? The control page and the log say what is wrong.
    #[cfg(target_os = "macos")]
    pub(super) fn check_displays(&mut self) {
        use winit::platform::macos::MonitorHandleExtMacOS;
        if Instant::now() < self.displays.next_check {
            return;
        }
        self.displays.next_check = Instant::now() + Duration::from_secs(1);
        for b in self.running.iter().flat_map(|r| &r.mes) {
            let Some(o) = b.out.as_ref().filter(|o| o.visible) else { continue };
            let id = o.window.fullscreen().and(o.window.current_monitor()).map(|m| m.native_id());
            let advice = id.and_then(|id| crate::display::check(id, crate::display::wanted_size(b.size), b.frame_rate));
            if o.surface.set_advice(advice.clone()) {
                log::info!("{}: output display: {}", b.name, advice.unwrap_or("fits the show".into()));
            }
        }
    }

    #[cfg(target_os = "macos")]
    pub(super) fn display_rate(&mut self, i: usize, fps: FrameRate) {
        use winit::platform::macos::MonitorHandleExtMacOS;
        let Some(b) = self.running.as_mut().and_then(|r| r.mes.get_mut(i)) else { return };
        let Some(o) = b.out.as_mut().filter(|o| o.visible) else { return };
        let Some(m) = o.window.current_monitor() else { return };
        match crate::display::set_rate(m.native_id(), fps) {
            Ok(s) => {
                o.switched = Some(match o.switched.take() {
                    Some(old) => s.after(old),
                    None => s,
                });
                log::info!("{}: output display set to {} fps", b.name, fps);
            }
            Err(e) => log::warn!("{}: output display: {}", b.name, e),
        }
    }
    #[cfg(not(target_os = "macos"))]
    pub(super) fn display_rate(&mut self, _: usize, _: FrameRate) {
        log::info!("the display's refresh rate is set in the system's settings here");
    }

    /// ME `i` runs at `fps` from now on: the display its window is fullscreen on is switched to fit.
    pub(super) fn me_frame_rate(&mut self, i: usize, fps: FrameRate) {
        let keep = self.opts.keep_display_mode;
        let Some(b) = self.running.as_mut().and_then(|r| r.mes.get_mut(i)) else { return };
        b.frame_rate = fps;
        #[cfg(target_os = "macos")]
        if let Some(o) = b.out.as_mut().filter(|o| o.visible && !keep) {
            use winit::platform::macos::MonitorHandleExtMacOS;
            let Some(m) = o.window.fullscreen().and(o.window.current_monitor()) else { return };
            match crate::display::switch(m.native_id(), crate::display::wanted_size(b.size), fps) {
                Ok(Some(s)) => {
                    o.switched = Some(match o.switched.take() {
                        Some(old) => s.after(old),
                        None => s,
                    });
                    log::info!("{}: output display switched for {} fps", b.name, fps);
                }
                Ok(None) => {}
                Err(e) => log::warn!("{}: output display: {}", b.name, e),
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = keep;
    }
}
