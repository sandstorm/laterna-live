//! The show's windows as the command loop sees them: which are open (told to the `Windows` port), and the commands that
//! act on an ME's first window (keys, a controller) or that a window's own close button sends. All of them are changes of
//! the routing.

use laterna_show_types::ids::MeId;
use laterna_core::ports::{ShownWindow, WindowUse};
use laterna_core::show::routing::display::DisplayId;
use laterna_core::show::routing::output_window::{OutputWindow, WindowId};
use laterna_core::show::routing::route::{self, describe, first_window, Route, Shown, Sink};
use laterna_core::show::settings::{FullScreen, Open};

use crate::render::multiview::rows_size;
use super::desk::Desk;
use super::output_commands::SETUP_RUNS;

impl Desk {
    /// The window side is told of the open windows whenever one of them changes.
    pub(super) fn follow_windows(&mut self) {
        let wanted: Vec<ShownWindow> = self.routing.routes.lock().iter().filter(|route| route.open.0).filter_map(|route| self.shown_window(route)).collect();
        if wanted != self.windows {
            self.ports.windows.show(wanted.clone());
            self.windows = wanted;
        }
    }

    /// The window of `route` with what it needs to know of its picture. None: no window, or its ME is stopped.
    fn shown_window(&self, route: &Route) -> Option<ShownWindow> {
        let window = *route.sink.window()?;
        let title = format!("Laterna Live — {}", route.name.as_ref().map_or_else(|| describe(route), |name| name.as_str().to_string()));
        match &route.shows {
            Shown::Multiview => {
                let size = rows_size(self.running_mes().map(|me| (me.frames.width, me.frames.height)));
                Some(ShownWindow { window, title, shows: WindowUse::Multiview, size, frame_rate: self.clock.frame_rate() })
            }
            Shown::Me { me: name, .. } => {
                let slot = self.mes.iter().find(|slot| slot.me.as_ref().is_some_and(|me| me.name == *name))?;
                let frames = &slot.me.as_ref()?.frames;
                Some(ShownWindow { window, title, shows: WindowUse::Program, size: (frames.width, frames.height), frame_rate: slot.frame_rate })
            }
        }
    }

    /// The first window of ME `me`.
    pub(super) fn window_of(&self, me: MeId) -> Option<OutputWindow> {
        let name = self.me(me)?.name.clone();
        first_window(&self.routing.routes.lock(), &name).map(|(_, window)| *window)
    }

    /// The operator closed a window: its output is switched off, its settings stay.
    pub(super) fn window_closed(&mut self, window: WindowId) {
        let is = |route: &Route| route.sink.window().is_some_and(|is| is.id == window);
        self.change_routes(|routes| routes.iter_mut().filter(|route| is(route)).for_each(|route| route.open = Open(false)));
    }

    /// The first window of ME `me` open, or closed. An ME without one gets one.
    pub(super) fn show_window(&mut self, me: MeId, open: Open) {
        self.change_window(me, open, |window| window);
    }

    /// The first window of ME `me` full screen on its display (and open), or a window there. An ME without one gets one,
    /// on a display no other fills.
    pub(super) fn full_screen(&mut self, me: MeId, on: FullScreen) {
        let free = self.free_display();
        self.change_window(me, Open(true), |window| OutputWindow { full_screen: on, display: window.display.or(free.filter(|_| on.0)), ..window });
    }

    /// The first window of ME `me` changed; `open`: from now on. An ME without one gets one, unless it is to be closed.
    fn change_window(&mut self, me: MeId, open: Open, change: impl Fn(OutputWindow) -> OutputWindow) {
        let Some(name) = self.me(me).map(|me| me.name.clone()) else { return };
        self.change_routes(|routes| {
            let first = first_window(routes, &name).map(|(_, window)| window.id);
            match first {
                Some(id) => {
                    for route in routes.iter_mut() {
                        match &mut route.sink {
                            Sink::Window(window) if window.id == id => *window = change(*window),
                            _ => continue,
                        }
                        route.open = open;
                    }
                }
                None if open.0 => routes.push(Route::program(Sink::Window(change(OutputWindow::new(route::free_window(routes)))), &name)),
                None => {}
            }
        });
    }

    /// The first display besides the main one that no window fills, else the main one.
    fn free_display(&self) -> Option<DisplayId> {
        let routes = self.routing.routes.lock();
        let filled: Vec<DisplayId> = routes.iter().filter(|route| route.open.0).filter_map(|route| route.sink.window()?.fills()).collect();
        (1..self.reported.displays.len()).chain([0]).map(DisplayId).find(|display| !filled.contains(display))
    }

    /// The routing changed, applied and saved; not while the setup has the cards, nor to one that cannot be.
    fn change_routes(&mut self, change: impl FnOnce(&mut Vec<Route>)) {
        if self.routing.setup.running() {
            return log::warn!("the windows stay as they are: {}", SETUP_RUNS);
        }
        let now = self.routing.routes.lock().clone();
        let mut routes = now.clone();
        change(&mut routes);
        if routes == now {
            return;
        }
        match route::check(&routes, &self.routing.mes()) {
            Ok(()) => self.apply_routes(None, routes),
            Err(e) => log::warn!("{}", e),
        }
    }
}
