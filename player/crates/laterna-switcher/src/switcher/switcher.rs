//! `Switcher`: starts the clock, the MEs and the command loop, and is what the window side holds.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::thread::JoinHandle;
use std::time::Instant;

use laterna_core::api::command::{MeCommand, WindowCommand};
use laterna_core::api::handle::{self, Handle};
use laterna_core::api::snapshot::OutputWindow;
use laterna_core::show::route::{Route, Sink};
use parking_lot::Mutex;

use crate::clock::{Clock, ClockThread};
use crate::me::{self, Cmd, MeSettings};
use crate::show::Show;
use super::config::{Config, Ending, MeInfo, Ports};
use super::desk::Desk;
use super::measure::{self, Measure};
use super::routing::Routing;
use super::watchdog;

pub struct Switcher {
    handle: Handle,
    shared: Arc<Shared>,
    /// counts the window side's frames (`alive`), for the watchdog
    alive: Arc<AtomicU64>,
    thread: Option<JoinHandle<()>>,
}

/// Between the `Switcher` and its loop.
#[derive(Default)]
pub(super) struct Shared {
    pub(super) quit: AtomicBool,
    pub(super) ending: Mutex<Option<Ending>>,
    pub(super) measure: Mutex<Option<Measure>>,
    /// the MEs as the window side needs them, and their command channels
    pub(super) mes: Mutex<Vec<MeInfo>>,
    pub(super) senders: Mutex<Vec<Sender<Cmd>>>,
    /// the MEs started again with new settings since the window side last asked
    pub(super) rebuilt: Mutex<Vec<usize>>,
}

impl Switcher {
    /// Starts the clock, the MEs (their outputs open) and the loop; returns once the first snapshot is published.
    pub fn start(config: Config, show: Show, ports: Ports) -> Result<Switcher, String> {
        if config.mes.is_empty() {
            return Err("no MEs".into());
        }
        if config.measure.is_some() {
            show.state.start_measuring();
        } else {
            show.state.stop_measuring();
        }
        if !config.restore {
            show.state.forget_last();
        }
        let clock = Arc::new(Clock::default());
        let specs = &config.mes;
        let master = match config.clock.as_deref() {
            Some("internal") => None,
            Some(name) => Some(specs.iter().position(|s| s.name == name).ok_or(format!("clock: no ME {}", name))?),
            None if specs.len() == 1 => Some(0),
            None => specs.iter().position(|s| s.routes.iter().any(|r| r.on && matches!(r.sink, Sink::DeckLink(_)))),
        };
        let clock_thread = match master {
            Some(m) => {
                log::info!("show clock: ME {}", specs[m].name);
                None
            }
            None => {
                log::info!("show clock: internal, {} fps", config.fps);
                Some(ClockThread::start(&clock, config.fps))
            }
        };
        let mut routes: Vec<Route> = specs.iter().flat_map(|s| s.routes.iter().cloned()).collect();
        let (mut handles, mut infos, mut windows, mut own_fps) = (vec![], vec![], vec![], vec![]);
        for (reader, spec) in config.mes.iter().cloned().enumerate() {
            let settings = MeSettings {
                rate: config.rate,
                automix: config.automix,
                fps: spec.config.fps.unwrap_or(config.fps),
                vsync: config.vsync,
                show: show.for_me(),
                clock: clock.clone(),
                master: master == Some(reader),
                reader,
            };
            let fps = settings.fps;
            own_fps.push(spec.config.fps.is_some());
            let name = spec.name.clone();
            let off = spec.routes.iter().any(|r| r.sink == Sink::Window && !r.on);
            let h = me::start(spec, ports.gl, settings, ports.outputs.clone()).map_err(|e| format!("ME {}: {}", name, e))?;
            let open = h.window.is_some() && !off;
            routes = routes.into_iter().map(|r| if r.sink == Sink::Window && r.me == h.name { r.with_on(open) } else { r }).collect();
            windows.push(OutputWindow { open: open && config.multiview, has: h.window.is_some(), display: h.window.and_then(|w| w.0) });
            h.send(Cmd::Me(MeCommand::Brightness(show.state.brightness(&h.name) as f32)));
            infos.push(MeInfo { name: h.name.clone(), frames: h.frames.clone(), window: h.window, window_open: open, fps });
            handles.push(h);
        }
        let shared = Arc::new(Shared { mes: Mutex::new(infos.clone()), senders: Mutex::new(handles.iter().map(|h| h.sender()).collect()), ..Default::default() });
        if let Some(s) = config.measure.as_ref() {
            // the ME with the largest picture, with an output window: as demanding as it gets
            let me = (0..infos.len()).max_by_key(|&i| infos[i].frames.width as i64 * infos[i].frames.height as i64).unwrap_or(0);
            if config.multiview && infos[me].window.is_none() {
                ports.windows.window(me, WindowCommand::Show { open: true, display: None });
            }
            *shared.measure.lock() = Some(Measure::new(me, measure::Settings { each: s.each, only: s.only.clone() }, &show.catalog.scenes())?);
        }
        let routing = Arc::new(Routing {
            mes: handles.iter().map(|h| (h.name.clone(), h.sender())).collect(),
            routes: Mutex::new(routes),
            config: ports.config.clone(),
            wizard: ports.wizard,
            setup: Default::default(),
        });
        let (handle, owner) = handle::pair();
        let (mark, alive) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)));
        let fps = infos.iter().map(|i| i.fps).collect();
        let mut desk = Desk {
            show_mes: ports.config.as_ref().and_then(|c| c.mes()),
            reload_on_air: config.reload_on_air,
            on_top: config.on_top,
            show_fps: config.fps,
            config,
            ports,
            show,
            owner,
            mes: handles,
            fps,
            own_fps,
            clock,
            clock_thread,
            routing,
            master,
            alive: alive.clone(),
            windows,
            displays: vec![],
            controller: Default::default(),
            answers: Default::default(),
            active: 0,
            published: Instant::now(),
            shared: shared.clone(),
            mark,
            watchdog: None,
        };
        desk.watchdog = Some(watchdog::start(desk.watched()));
        desk.publish();
        let thread = std::thread::Builder::new().name("switcher".into()).spawn(move || desk.run()).map_err(|e| e.to_string())?;
        Ok(Switcher { handle, shared, alive, thread: Some(thread) })
    }

    pub fn handle(&self) -> Handle {
        self.handle.clone()
    }

    /// The MEs, in the show's order (their number does not change while it runs; one may be started again with new
    /// settings: `rebuilt`).
    pub fn mes(&self) -> Vec<MeInfo> {
        self.shared.mes.lock().clone()
    }

    /// The MEs started again with new settings (name, size, keys, frame rate) since the last call: their frames are
    /// new, an output window has to be handed to them again.
    pub fn rebuilt(&self) -> Vec<usize> {
        std::mem::take(&mut *self.shared.rebuilt.lock())
    }

    /// ME `me` presents to this window from now on (None: the window is hidden).
    pub fn present_window(&self, me: usize, surface: Option<Arc<me::OutSurface>>) {
        if let Some(tx) = self.shared.senders.lock().get(me) {
            let _ = tx.send(Cmd::Window(surface));
        }
    }

    /// The window side got through another frame (the watchdog says when it no longer does).
    pub fn alive(&self) {
        self.alive.fetch_add(0x100, Ordering::Relaxed);
    }

    /// The switcher wants to end, and why.
    pub fn ending(&self) -> Option<Ending> {
        *self.shared.ending.lock()
    }

    /// A measuring run's table (also of one that ended early), once; `renderer`: the GPU it ran on.
    pub fn measure_report(&self, renderer: &str) -> Option<String> {
        let m = self.shared.measure.lock().take()?;
        let s = self.handle.snapshot();
        let me = s.mes.get(m.me)?;
        let window = match me.window {
            Some(OutputWindow { open: true, display: Some(d), .. }) => format!("output window fullscreen on display {}", d),
            Some(OutputWindow { open: true, .. }) => "output window".into(),
            _ => "no output window".into(),
        };
        let pace = me.view.pace.as_secs_f64();
        let about = format!("{} {}x{}, {:.1} ms a frame ({:.0}/s), {}, {}", me.name, me.size.0, me.size.1, pace * 1000.0, 1.0 / pace.max(1e-6), window, renderer);
        Some(m.report(&about))
    }
}

impl Drop for Switcher {
    /// The loop ends: the state is written, the MEs close their outputs.
    fn drop(&mut self) {
        self.shared.quit.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
