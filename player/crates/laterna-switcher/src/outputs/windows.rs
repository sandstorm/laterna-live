//! `Windows`: the windows among a thread's outputs. The window system's thread makes them and hands them over
//! in `PresentedWindows`; this one presents to them. One of them may set its pace, the others never make it wait.

use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_base_gl::OffscreenGlContext;
use laterna_core::show::routing::route::Route;

use super::presented_window::{PresentedWindow, PresentedWindows};

/// Between two tries to present to a window that failed.
const RETRY: Duration = Duration::from_secs(1);

/// The windows of a thread's routes, in their order.
pub struct Windows {
    presented_windows: Arc<PresentedWindows>,
    pub(super) list: Vec<WindowOutput>,
}

/// A routed window that is switched on.
pub(super) struct WindowOutput {
    pub(super) route: Route,
    /// None: the window is not there (yet)
    pub(super) presented: Option<Arc<PresentedWindow>>,
    /// presenting to it failed: why, and when it is tried again
    pub(super) down: Option<(String, Instant)>,
}

impl WindowOutput {
    fn new(route: Route) -> WindowOutput {
        WindowOutput { route, presented: None, down: None }
    }

    /// The window to present to now (none: it is not there, one without an area, or one that waits after a failure).
    pub(super) fn due(&self) -> Option<Arc<PresentedWindow>> {
        let waits = self.down.as_ref().is_some_and(|(_, again)| Instant::now() < *again);
        self.presented.clone().filter(|window| !waits && window.size().0 > 0 && window.size().1 > 0)
    }

    /// How presenting went; what there is to log.
    pub(super) fn presented(&mut self, result: Result<(), String>) -> Option<String> {
        let Err(e) = result else { return self.down.take().map(|_| "back".to_string()) };
        let said = self.down.is_none().then(|| format!("OUTPUT DOWN: {}", e));
        self.down = Some((e, Instant::now() + RETRY));
        said
    }
}

impl Windows {
    /// The windows of `routes`, as far as they are in `presented_windows`.
    pub(super) fn new(presented_windows: Arc<PresentedWindows>, routes: &[Route]) -> Windows {
        let mut windows = Windows { presented_windows, list: vec![] };
        windows.take(routes);
        windows.find();
        windows
    }

    /// The windows of `routes` from now on, those it has kept.
    fn take(&mut self, routes: &[Route]) {
        let mut before = std::mem::take(&mut self.list);
        for route in routes.iter().filter(|route| route.open.0 && route.sink.window().is_some()) {
            let kept = before.iter().position(|window| window.route.sink.is(&route.sink)).map(|i| before.swap_remove(i));
            self.list.push(WindowOutput { route: route.clone(), ..kept.unwrap_or_else(|| WindowOutput::new(route.clone())) });
        }
    }

    /// Each window as `PresentedWindows` has it now; true: one it had is gone.
    fn find(&mut self) -> bool {
        let mut lost = false;
        for window in &mut self.list {
            let now = window.route.sink.window().and_then(|window| self.presented_windows.get(window.id));
            if window.presented.as_ref().map(Arc::as_ptr) != now.as_ref().map(Arc::as_ptr) {
                lost |= window.presented.is_some();
                (window.presented, window.down) = (now, None);
            }
        }
        lost
    }

    pub(super) fn look_up(&mut self, gl: &OffscreenGlContext) {
        if self.find() {
            // the window that is gone may be this context's current one
            gl.make_current_surfaceless();
        }
    }

    /// The windows `routes` no longer names are let go.
    pub(super) fn close_unrouted(&mut self, routes: &[Route], gl: &OffscreenGlContext) {
        let count = self.list.len();
        self.list.retain(|window| routes.iter().any(|route| route.sink.is(&window.route.sink)));
        if self.list.len() != count {
            gl.make_current_surfaceless();
        }
    }

    /// The windows of `routes`: new ones, and those there are with their route as it is now.
    pub(super) fn open_routed(&mut self, routes: &[Route], gl: &OffscreenGlContext) {
        self.take(routes);
        self.look_up(gl);
    }

    pub(super) fn let_go(&mut self, gl: &OffscreenGlContext) {
        if self.shown().next().is_some() {
            gl.make_current_surfaceless();
        }
        self.list.clear();
    }

    /// The windows that are there.
    pub fn shown(&self) -> impl Iterator<Item = (&Route, &Arc<PresentedWindow>)> {
        self.list.iter().filter_map(|window| Some((&window.route, window.presented.as_ref()?)))
    }

    /// The window whose display may set the thread's pace: the first full screen one, else the first; only one that is
    /// presented to now, else a window that failed or has no area would leave the thread without a pace.
    pub fn pacing(&self) -> Option<&Arc<PresentedWindow>> {
        let fills = |route: &Route| route.sink.window().is_some_and(|window| window.fills().is_some());
        let due = || self.list.iter().filter(|window| window.due().is_some()).filter_map(|window| Some((&window.route, window.presented.as_ref()?)));
        let full_screen = due().find(|(route, _)| fills(route));
        full_screen.or_else(|| due().next()).map(|(_, window)| window)
    }

    pub(super) fn down(&self) -> impl Iterator<Item = (Route, String)> + '_ {
        self.list.iter().filter_map(|window| Some((window.route.clone(), window.down.as_ref()?.0.clone())))
    }
}

#[cfg(test)]
mod tests {
    use laterna_base_gl as gl;
    use laterna_core::show::routing::display::DisplayId;
    use laterna_core::show::routing::output_window::{OutputWindow, WindowId};
    use laterna_core::show::routing::route::Sink;
    use laterna_core::show::settings::FullScreen;

    use super::*;

    /// A window that failed, or has no area, does not set the pace: the next one does, or none (the system clock).
    #[test]
    fn only_a_window_presented_to_sets_the_pace() {
        let _gl = gl::TEST_LOCK.lock();
        let gl = OffscreenGlContext::new(16, 16).unwrap();
        let presented_windows = Arc::new(PresentedWindows::default());
        let mut sized = vec![];
        for id in [1, 2] {
            let window = Arc::new(PresentedWindow::new(gl.create_offscreen_surface((32, 18)).unwrap(), None));
            window.set_size(32, 18);
            presented_windows.put(WindowId(id), window.clone());
            sized.push(window);
        }
        let full_screen = OutputWindow { display: Some(DisplayId(0)), full_screen: FullScreen(true), ..OutputWindow::new(WindowId(1)) };
        let routes = [Route::program(Sink::Window(OutputWindow::new(WindowId(2))), &"A".into()), Route::program(Sink::Window(full_screen), &"A".into())];
        let mut windows = Windows::new(presented_windows, &routes);
        let pacing = |windows: &Windows| windows.pacing().map(Arc::as_ptr);
        assert_eq!(pacing(&windows), Some(Arc::as_ptr(&sized[0])), "the full screen one");
        windows.list[1].presented(Err("lost".into()));
        assert_eq!(pacing(&windows), Some(Arc::as_ptr(&sized[1])), "the other while it waits");
        sized[1].set_size(0, 0);
        assert_eq!(pacing(&windows), None);
    }
}
