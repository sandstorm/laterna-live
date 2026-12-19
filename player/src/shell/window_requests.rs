//! Carrying out the switcher's window requests on the main thread, and telling it which displays are connected.

use std::time::{Duration, Instant};

use laterna_core::api::command::{Command, MeId, OutputCommand, WindowCommand};
use laterna_core::show::settings::AlwaysOnTop;
use winit::event_loop::ActiveEventLoop;
use winit::window::WindowLevel;

use super::window_port::WindowsRequest;
use super::state::WindowChange;
use super::Shell;

impl Shell {
    /// What the switcher asked meanwhile.
    pub(super) fn windows_requested(&mut self, el: &ActiveEventLoop) {
        let requests: Vec<WindowsRequest> = self.output_windows.requests.try_iter().collect();
        for a in requests {
            match a {
                WindowsRequest::Window(i, WindowCommand::Toggle) => {
                    let open = self.me_window(i).and_then(|b| b.out.as_ref()).is_some_and(|o| o.visible);
                    self.output_windows.changes.push(WindowChange { me: i, open: !open, fullscreen: false });
                }
                WindowsRequest::Window(i, WindowCommand::Fullscreen) => self.output_windows.changes.push(WindowChange { me: i, open: true, fullscreen: true }),
                WindowsRequest::Window(i, WindowCommand::Show { open, display }) => {
                    let Some(b) = self.running.as_mut().and_then(|r| r.mes.get_mut(i)) else { continue };
                    if let Some(m) = display.and_then(|d| el.available_monitors().nth(d)) {
                        // to another display: closed first (that one gets its mode back)
                        if b.monitor.as_ref() != Some(&m) && b.out.as_ref().is_some_and(|o| o.visible) {
                            self.output_windows.changes.push(WindowChange::hide(i));
                        }
                        (b.monitor, b.full) = (Some(m), true);
                    }
                    self.output_windows.changes.push(WindowChange { me: i, open, fullscreen: b.full });
                }
                WindowsRequest::AlwaysOnTop(AlwaysOnTop(on)) => {
                    if let Some((_, w)) = self.running.as_ref().and_then(|r| r.mv_window.as_ref()) {
                        w.set_window_level(if on { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal });
                    }
                }
                WindowsRequest::DisplayRate(i, fps) => self.display_rate(i, fps),
                WindowsRequest::FrameRate(i, fps) => self.me_frame_rate(i, fps),
            }
        }
        for WindowChange { me: i, open, fullscreen: full } in std::mem::take(&mut self.output_windows.changes) {
            let name = self.me_window(i).map(|b| b.name.clone()).unwrap_or_default();
            match self.set_output(el, i, open, full) {
                Ok(()) => log::info!("{}: output window {}", name, if open { "open" } else { "hidden" }),
                Err(e) => log::warn!("{}: output window: {}", name, e),
            }
            let is = self.me_window(i).and_then(|b| b.out.as_ref()).is_some_and(|o| o.visible);
            self.send(Command::Outputs(OutputCommand::WindowShown(MeId(i), is)));
        }
        if Instant::now() >= self.displays.next_listing {
            self.displays.next_listing = Instant::now() + Duration::from_secs(1);
            let main = el.primary_monitor();
            let displays: Vec<String> = el
                .available_monitors()
                .enumerate()
                .map(|(k, m)| {
                    let (name, s) = (m.name().unwrap_or(format!("display {}", k)), m.size());
                    format!("{} {}×{}{}", name, s.width, s.height, if main.as_ref() == Some(&m) { " (main display)" } else { "" })
                })
                .collect();
            if displays != self.displays.told {
                self.displays.told = displays.clone();
                self.send(Command::Outputs(OutputCommand::Displays(displays)));
            }
        }
        #[cfg(target_os = "macos")]
        self.check_displays();
    }
}
