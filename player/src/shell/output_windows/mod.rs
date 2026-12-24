//! The show's windows: opened, moved, made full screen or hidden as the switcher wants them (through its `Windows` port,
//! port.rs), each an `OpenWindow` (open_window.rs, display_mode.rs) a presenting thread draws into; the displays plugged
//! in told to the switcher (displays.rs). Only the main thread may create windows, so what is asked waits in a channel
//! until `follow` runs with the event loop.

mod display_mode;
mod displays;
mod open_window;
mod port;

use laterna_base_gl::OffscreenGlContext;
use laterna_core::api::command::InternalCommand;
use laterna_core::ports::ShownWindow;
use laterna_core::show::output_window::WindowId;
use laterna_switcher::switcher::Switcher;
use winit::event_loop::ActiveEventLoop;

use display_mode::would_switch;
use displays::Displays;
use open_window::{monitor, OpenWindow};
pub(super) use open_window::WindowSettings;
pub(super) use port::OutputWindowsPort;
use port::{PortEnd, WindowRequest};

/// The windows, what the switcher asks of them, the displays plugged in and their refresh rates.
pub(super) struct OutputWindows {
    /// All made so far: those that are not open are hidden, for when they are again (the window system may still
    /// animate one that just closed).
    windows: Vec<OpenWindow>,
    /// The main thread's end of the switcher's `Windows` port.
    port: PortEnd,
    /// The displays plugged in, as told to the switcher.
    displays: Displays,
    settings: WindowSettings,
}

impl OutputWindows {
    /// No windows yet. `port`: the end of the `OutputWindowsPort` the switcher was started with.
    pub(super) fn new(port: PortEnd, settings: WindowSettings) -> OutputWindows {
        OutputWindows { windows: vec![], port, displays: Displays::new(), settings }
    }

    /// Carries out what the switcher asked meanwhile; tells it the displays plugged in when they change.
    pub(super) fn follow(&mut self, switcher: &Switcher, gl: &OffscreenGlContext, el: &ActiveEventLoop) {
        let mut wanted = None;
        let requests: Vec<WindowRequest> = self.port.requests.try_iter().collect();
        for request in requests {
            match request {
                // (the newest counts)
                WindowRequest::Show(windows) => wanted = Some(windows),
                WindowRequest::DisplayRate(id, fps) => self.set_display_rate(id, fps, switcher),
            }
        }
        if let Some(wanted) = wanted {
            self.show(wanted, switcher, gl, el);
        }
        if let Some(displays) = self.displays.changed(el) {
            switcher.handle().send(InternalCommand::Displays(displays));
            self.place_again(switcher, el);
        }
        #[cfg(target_os = "macos")]
        if self.displays.check_due() {
            self.windows.iter().for_each(OpenWindow::check_display);
        }
    }

    /// Exactly the windows `wanted` are open: the others are closed first (a display one of them filled may be wanted).
    fn show(&mut self, wanted: Vec<ShownWindow>, switcher: &Switcher, gl: &OffscreenGlContext, el: &ActiveEventLoop) {
        let is_wanted = |window: &OpenWindow| wanted.iter().any(|shown| is_for(window, shown));
        let gone: Vec<usize> = (0..self.windows.len()).filter(|i| self.windows[*i].visible && !is_wanted(&self.windows[*i])).collect();
        for i in gone {
            self.close(i, switcher);
        }
        for shown in wanted {
            let i = match self.windows.iter().position(|window| is_for(window, &shown)) {
                Some(i) if self.windows[i].visible && self.windows[i].shown == shown => continue,
                Some(i) => i,
                None => match OpenWindow::create(shown.clone(), el, gl, self.settings) {
                    Ok(window) => {
                        self.windows.push(window);
                        self.windows.len() - 1
                    }
                    Err(e) => {
                        log::warn!("{}: {}", shown.title, e);
                        continue;
                    }
                },
            };
            self.show_one(i, &shown, switcher, el);
        }
    }

    /// Window `i` as `shown` says. While a display changes its mode for it, no thread presents to any window.
    fn show_one(&mut self, i: usize, shown: &ShownWindow, switcher: &Switcher, el: &ActiveEventLoop) {
        let window = &self.windows[i];
        let fills = shown.window.fills().and_then(|display| monitor(el, display));
        let leaves = window.has_switched() && window.filled != fills;
        let enters = fills.as_ref().is_some_and(|display| would_switch(shown, display, self.settings));
        let was_visible = window.visible;
        let released = if leaves || enters { self.visible() } else { vec![] };
        let all_let_go = self.release(switcher, &released);
        if leaves && !all_let_go {
            // its display would get its mode back while a thread may still present
            return self.present_again(switcher, &released);
        }
        let settings = WindowSettings { keep_display_mode: self.settings.keep_display_mode || !all_let_go, ..self.settings };
        let window = &mut self.windows[i];
        window.show(shown, el, settings);
        if enters && window.visible && was_visible {
            // it filled the display before: only what it shows, or its frame rate, is another now
            window.switch_display(settings);
        }
        if !was_visible {
            log::info!("{}: open", shown.title);
            switcher.present_window(window.id(), window.presented.clone());
        }
        self.present_again(switcher, &released);
    }

    /// Hides window `i`. If its display gets its mode back with that, no thread presents to any window meanwhile.
    fn close(&mut self, i: usize, switcher: &Switcher) {
        let released = if self.windows[i].has_switched() { self.visible() } else { vec![self.windows[i].id()] };
        let let_go = self.release(switcher, &released);
        let window = &mut self.windows[i];
        window.hide(let_go);
        log::info!("{}: closed", window.shown.title);
        self.present_again(switcher, &released);
    }

    /// Windows whose display was not connected go there now, if it is.
    fn place_again(&mut self, switcher: &Switcher, el: &ActiveEventLoop) {
        for i in 0..self.windows.len() {
            let window = &self.windows[i];
            let connected = window.shown.window.display.is_some_and(|display| monitor(el, display).is_some());
            if window.visible && window.misplaced && connected {
                let shown = window.shown.clone();
                self.show_one(i, &shown, switcher, el);
            }
        }
    }

    /// The display window `id` is on set to `fps`, while no thread presents to a window; not at all when one does not
    /// let go of its window.
    fn set_display_rate(&mut self, id: WindowId, fps: laterna_core::FrameRate, switcher: &Switcher) {
        let Some(i) = self.windows.iter().position(|window| window.visible && window.id() == id) else { return };
        let released = self.visible();
        if self.release(switcher, &released) {
            self.windows[i].set_display_rate(fps);
        }
        self.present_again(switcher, &released);
    }

    /// The open windows.
    fn visible(&self) -> Vec<WindowId> {
        self.windows.iter().filter(|window| window.visible).map(OpenWindow::id).collect()
    }

    /// Nobody presents to `windows` any more; false: not all threads answered.
    fn release(&self, switcher: &Switcher, windows: &[WindowId]) -> bool {
        let released = windows.is_empty() || switcher.release_windows(windows);
        if !released {
            log::warn!("a window is still in use: its display keeps its mode");
        }
        released
    }

    /// Those of `windows` that are still open are presented to again.
    fn present_again(&self, switcher: &Switcher, windows: &[WindowId]) {
        for window in self.windows.iter().filter(|window| window.visible && windows.contains(&window.id())) {
            switcher.present_window(window.id(), window.presented.clone());
        }
    }

    /// The show's number of the window system's window `id`, if it is open.
    pub(super) fn id_of(&self, id: winit::window::WindowId) -> Option<WindowId> {
        self.windows.iter().find(|window| window.visible && window.window.id() == id).map(OpenWindow::id)
    }

    /// The window system's window `id` moved to a display with another scale: its plain look again.
    pub(super) fn rescaled(&self, id: winit::window::WindowId) {
        if let Some(window) = self.windows.iter().find(|window| window.window.id() == id) {
            crate::window::plain_output(&window.window);
        }
    }

    /// Every round: the open windows' sizes and displays for the threads that present to them, their refresh rates for
    /// the switcher.
    pub(super) fn track(&self) {
        self.port.refresh_rates.set(self.windows.iter().filter(|window| window.visible).map(|window| (window.id(), window.track())).collect());
    }
}

/// `window` can be the one `shown` wants. (The multiview's look is another from the start, so a window that goes from an
/// ME to the multiview is a new one.)
fn is_for(window: &OpenWindow, shown: &ShownWindow) -> bool {
    window.id() == shown.window.id && window.shown.shows == shown.shows
}
