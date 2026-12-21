//! The ME output windows for HDMI: one per ME, opened, made fullscreen or hidden as the switcher requests (through
//! its `Windows` port, port.rs), each on its display (me_output_window.rs, display_mode.rs); the displays plugged in
//! told to the switcher (displays.rs). Only the main thread may create windows, so the requests wait in a channel
//! until `follow` runs with the event loop.

mod display_mode;
mod displays;
mod me_output_window;
mod port;

use laterna_base_gl::OffscreenGlContext;
use laterna_core::api::command::{InternalCommand, MeId, WindowCommand, WindowPlace};
use laterna_core::show::config::OutputWindow;
use laterna_switcher::switcher::{MeInfo, Switcher};
use winit::event_loop::ActiveEventLoop;
use winit::window::WindowId;

use displays::Displays;
use me_output_window::MeOutputWindow;
pub(super) use me_output_window::OutputWindowSettings;
use port::{OutputWindowRequest, PortEnd};
pub(super) use port::{MultiviewRequest, OutputWindowsPort};

/// The ME output windows, the switcher's requests of them, the displays plugged in and their refresh rates.
pub(super) struct OutputWindows {
    /// One per ME, in the switcher's order.
    windows: Vec<MeOutputWindow>,
    /// The main thread's end of the switcher's `Windows` port: its requests, the refresh rates it reads.
    port: PortEnd,
    /// Windows to open or hide at the next `follow` (it has the event loop): the ones opened at the start, the
    /// switcher's requests, a window closed by its close button.
    pending: Vec<PendingShow>,
    /// The displays plugged in, as told to the switcher.
    displays: Displays,
    settings: OutputWindowSettings,
}

/// An output window to open or hide at the next `follow`.
struct PendingShow {
    me: usize,
    open: bool,
    fullscreen: bool,
}

impl OutputWindows {
    /// The windows for the switcher's MEs `mes`; those configured to open at the start open at the first `follow`.
    /// `port`: the end of the `OutputWindowsPort` the switcher was started with.
    pub(super) fn new(port: PortEnd, mes: &[MeInfo], el: &ActiveEventLoop, settings: OutputWindowSettings) -> OutputWindows {
        let mut windows = vec![];
        let mut pending = vec![];
        for (i, m) in mes.iter().enumerate() {
            // a display that is not connected (the show's HDMI output on a laptop alone): a plain window on the main
            // display instead, so the show still starts
            let mut missing = false;
            let display = match m.window {
                Some(OutputWindow { display: Some(d), .. }) => match el.available_monitors().nth(d.0) {
                    Some(mon) => Some(mon),
                    None => {
                        log::warn!("{}: display {} is not connected: output window on the main display, not fullscreen", m.name, d.0);
                        missing = true;
                        el.primary_monitor().or_else(|| el.available_monitors().next())
                    }
                },
                _ => el.primary_monitor().or_else(|| el.available_monitors().next()),
            };
            let fullscreen = m.window.is_some_and(|w| w.fullscreen) && !missing;
            if m.window_open {
                pending.push(PendingShow { me: i, open: true, fullscreen });
            }
            windows.push(MeOutputWindow::new(m, display, fullscreen));
        }
        OutputWindows { windows, port, pending, displays: Displays::new(), settings }
    }

    /// Carries out what the switcher requested meanwhile and the windows waiting to open or hide; tells the switcher
    /// the displays plugged in when they change. Returns what was requested of the multiview's window.
    pub(super) fn follow(&mut self, switcher: &Switcher, gl: &OffscreenGlContext, el: &ActiveEventLoop) -> Vec<MultiviewRequest> {
        let mut multiview = vec![];
        let requests: Vec<OutputWindowRequest> = self.port.requests.try_iter().collect();
        for r in requests {
            match r {
                OutputWindowRequest::Window(i, WindowCommand::Fullscreen) => self.pending.push(PendingShow { me: i, open: true, fullscreen: true }),
                OutputWindowRequest::Window(i, WindowCommand::Show { open, place }) => {
                    let Some(w) = self.windows.get_mut(i) else { continue };
                    match place {
                        Some(WindowPlace::Display(display)) => {
                            if let Some(m) = el.available_monitors().nth(display.0) {
                                // to another display: closed first (that one gets its mode back)
                                if w.display.as_ref() != Some(&m) && w.visible().is_some() {
                                    self.pending.push(PendingShow { me: i, open: false, fullscreen: false });
                                }
                                (w.display, w.fullscreen) = (Some(m), true);
                            }
                        }
                        Some(WindowPlace::Floating) => w.fullscreen = false,
                        // (perhaps made fullscreen by hand)
                        None => w.fullscreen |= w.is_fullscreen(),
                    }
                    self.pending.push(PendingShow { me: i, open, fullscreen: w.fullscreen });
                }
                OutputWindowRequest::Multiview(request) => multiview.push(request),
                OutputWindowRequest::DisplayRate(i, fps) => {
                    if self.windows.get(i).is_some_and(|w| w.visible().is_some()) {
                        self.while_released(switcher, |windows| windows[i].set_display_rate(fps));
                    }
                }
                OutputWindowRequest::FrameRate(i, fps) => {
                    let Some(w) = self.windows.get_mut(i) else { continue };
                    w.frame_rate = fps;
                    let settings = self.settings;
                    if w.needs_switch(settings) {
                        self.while_released(switcher, |windows| windows[i].switch_display(settings));
                    }
                }
            }
        }
        for PendingShow { me, open, fullscreen } in std::mem::take(&mut self.pending) {
            let Some(w) = self.windows.get(me) else { continue };
            // a display that changes its mode: no ME presents meanwhile; else only a window that goes is let go
            let switches = if open { w.switches_when_shown(fullscreen, self.settings) } else { w.switches_when_hidden() };
            let release: Vec<usize> = if switches { self.shown() } else { self.shown().into_iter().filter(|i| !open && *i == me).collect() };
            let released = self.release(switcher, &release);
            let w = &mut self.windows[me];
            let result = if open {
                let settings = OutputWindowSettings { keep_display_mode: self.settings.keep_display_mode || !released, ..self.settings };
                w.show(me, fullscreen, el, gl, switcher, settings)
            } else {
                w.hide(released);
                Ok(())
            };
            match result {
                Ok(()) => log::info!("{}: output window {}", w.name, if open { "open" } else { "hidden" }),
                Err(e) => log::warn!("{}: output window: {}", w.name, e),
            }
            switcher.handle().send(InternalCommand::WindowShown(MeId(me), w.visible().is_some()));
            self.present_again(switcher, &release);
        }
        if let Some(displays) = self.displays.changed(el) {
            switcher.handle().send(InternalCommand::Displays(displays));
        }
        #[cfg(target_os = "macos")]
        if self.displays.check_due() {
            self.windows.iter().for_each(MeOutputWindow::check_display);
        }
        multiview
    }

    /// Runs `change`, which switches a display's mode, while no ME presents to a window; not at all when one does not
    /// let go of its window.
    fn while_released(&mut self, switcher: &Switcher, change: impl FnOnce(&mut [MeOutputWindow])) {
        let shown = self.shown();
        if self.release(switcher, &shown) {
            change(&mut self.windows);
        }
        self.present_again(switcher, &shown);
    }

    /// The MEs whose window is shown.
    fn shown(&self) -> Vec<usize> {
        (0..self.windows.len()).filter(|i| self.windows[*i].visible().is_some()).collect()
    }

    /// The MEs `which` let go of their windows; false: not all did.
    fn release(&self, switcher: &Switcher, which: &[usize]) -> bool {
        let released = which.is_empty() || switcher.release_windows(which);
        if !released {
            log::warn!("an output window is still in use: its display keeps its mode");
        }
        released
    }

    /// The MEs `which` present to their windows again, those that are still shown.
    fn present_again(&self, switcher: &Switcher, which: &[usize]) {
        for &me in which {
            if let Some(o) = self.windows[me].visible() {
                switcher.present_window(me, Some(o.surface.clone()));
            }
        }
    }

    /// The ME whose output window `id` is, if it is one.
    pub(super) fn me_of(&self, id: WindowId) -> Option<usize> {
        self.windows.iter().position(|w| w.is(id))
    }

    /// The close button of ME `me`'s window: hidden at the next `follow`.
    pub(super) fn close_requested(&mut self, me: usize) {
        self.pending.push(PendingShow { me, open: false, fullscreen: false });
    }

    /// ME `me`'s window moved to a display with another scale: its plain look again.
    pub(super) fn rescaled(&self, me: usize) {
        if let Some(o) = self.windows.get(me).and_then(|w| w.native.as_ref()) {
            crate::window::plain_output(&o.window);
        }
    }

    /// Every frame: the shown windows' sizes and displays handed to their MEs, their refresh rates to the switcher.
    pub(super) fn track(&self) {
        self.port.refresh_rates.set(self.windows.iter().map(MeOutputWindow::track).collect());
    }

    /// The switcher rebuilt MEs `which` (now `mes`): their names, sizes and frame rates, a shown window handed to the
    /// new ME.
    pub(super) fn rebuilt(&mut self, which: &[usize], mes: &[MeInfo], switcher: &Switcher) {
        for &i in which {
            if let (Some(m), Some(w)) = (mes.get(i), self.windows.get_mut(i)) {
                w.rebuilt(i, m, switcher);
            }
        }
    }
}
