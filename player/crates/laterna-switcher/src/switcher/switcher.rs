//! `Switcher`: starts the clock, the MEs and the command loop, and is what the window side holds.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use laterna_core::api::command::{MeCommand, MeId, WindowCommand};
use laterna_core::api::handle::{self, SwitcherHandle};
use laterna_core::api::snapshot::OutputWindowState;
use laterna_core::show::config::{MultiviewWindow, Reference};
use laterna_core::show::route::{Route, Sink};
use laterna_core::show::settings::{Startup, WindowMode};
use parking_lot::Mutex;

use crate::clock::{Clock, ClockRole, ClockThread, FrameRate};
use crate::me::{self, Cmd, MeSettings};
use crate::show::Show;
use super::config::{Config, Ending, MeInfo, Ports};
use super::desk::Desk;
use super::me_slot::MeSlot;
use super::operator::OperatorSettings;
use super::show_clock::ShowClock;
use super::measure::{self, Measure};
use super::routing::Routing;
use super::timelines::Timelines;
use super::watchdog::Watchdog;

/// How long an ME may take to let go of its window (a frame, unless it hangs).
const RELEASE_WAIT: Duration = Duration::from_secs(1);

pub struct Switcher {
    handle: SwitcherHandle,
    shared: Arc<Shared>,
    clock: Arc<Clock>,
    /// Counts the main thread's frames (`alive`), for the watchdog.
    main_thread_frames: Arc<AtomicU64>,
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
    /// a routing's frame rate, set by its thread once the routes are in; the loop sets it in its next round
    pub(super) show_frame_rate: Mutex<Option<FrameRate>>,
}

impl Switcher {
    /// Starts the clock, the MEs (their outputs open) and the loop; returns once the first snapshot is published.
    pub fn start(config: Config, show: Show, ports: Ports) -> Result<Switcher, String> {
        if config.mes.is_empty() {
            return Err("no MEs".into());
        }
        prepare_state(&config, &show);
        let clock = Arc::new(Clock::default());
        show.timelines.set_clock(clock.clone());
        let leader = leader_me(&config)?;
        let clock_thread = start_clock(&config, &clock, leader);
        let started = start_mes(&config, &show, &ports, &clock, leader)?;
        let senders = started.slots.iter().flat_map(|slot| &slot.me).map(|me| me.sender()).collect();
        let shared = Arc::new(Shared { mes: Mutex::new(started.infos.clone()), senders: Mutex::new(senders), ..Default::default() });
        if let Some(asked) = config.measure.as_ref() {
            *shared.measure.lock() = Some(start_measuring(asked, &config, &show, &ports, &started.infos)?);
        }
        let mes = started.slots.iter().flat_map(|slot| &slot.me).map(|me| (me.name.clone(), me.sender())).collect();
        let multiview = config.multiview.as_ref().map(|window| OutputWindowState { open: window.open, has: true, display: window.display });
        let routes = started.routes.into_iter().chain(config.multiview.iter().map(MultiviewWindow::route)).collect();
        let routing = Arc::new(Routing { mes, routes: Mutex::new(routes), multiview: Mutex::new(multiview.unwrap_or_default()), config: ports.config.clone(), wizard: ports.wizard, setup: Default::default() });
        let (handle, inbox) = handle::pair();
        let main_thread_frames = Arc::new(AtomicU64::new(0));
        let operator = OperatorSettings { active_me: MeId(0), mode: Default::default(), editor_reload: config.editor_reload, always_on_top: config.always_on_top, surface: Default::default(), displays: vec![] };
        let timelines = Timelines::new(ports.timelines.clone(), show.timelines.clone());
        let mut desk = Desk {
            show_mes: ports.config.as_ref().and_then(|config| config.mes()),
            clock: ShowClock::new(config.frame_rate, clock.clone(), leader, clock_thread),
            operator,
            config,
            ports,
            show,
            inbox,
            mes: started.slots,
            routing,
            answers: Default::default(),
            published: Instant::now(),
            shared: shared.clone(),
            watchdog: Watchdog::new(main_thread_frames.clone()),
            timelines,
        };
        desk.find_timelines();
        desk.watch();
        desk.publish();
        let thread = std::thread::Builder::new().name("switcher".into()).spawn(move || desk.run()).map_err(|e| e.to_string())?;
        Ok(Switcher { handle, shared, clock, main_thread_frames, thread: Some(thread) })
    }

    pub fn handle(&self) -> SwitcherHandle {
        self.handle.clone()
    }

    /// The show clock now, seconds.
    pub fn show_time(&self) -> f64 {
        self.clock.seconds()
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
        if let Some(sender) = self.shared.senders.lock().get(me) {
            let _ = sender.send(Cmd::Window(surface));
        }
    }

    /// The MEs `which` stop presenting to their windows; returns once they have. False: one did not answer in time (it
    /// may still hold its window). Before a display's mode changes: an ME that presents meanwhile can block, and with it
    /// every thread that uses GL and the window system.
    pub fn release_windows(&self, which: &[usize]) -> bool {
        let waiting: Vec<_> = {
            let senders = self.shared.senders.lock();
            let release = |me: &usize| {
                let (released, answer) = std::sync::mpsc::channel();
                // (an ME that has ended holds no window)
                senders.get(*me)?.send(Cmd::ReleaseWindow(released)).ok().map(|()| answer)
            };
            which.iter().filter_map(release).collect()
        };
        let until = Instant::now() + RELEASE_WAIT;
        waiting.iter().all(|answer| answer.recv_timeout(until.saturating_duration_since(Instant::now())) != Err(RecvTimeoutError::Timeout))
    }

    /// The window side got through another frame (the watchdog says when it no longer does).
    pub fn alive(&self) {
        self.main_thread_frames.fetch_add(0x100, Ordering::Relaxed);
    }

    /// The switcher wants to end, and why.
    pub fn ending(&self) -> Option<Ending> {
        *self.shared.ending.lock()
    }

    /// A measuring run's table (also of one that ended early), once; `renderer`: the GPU it ran on.
    pub fn measure_report(&self, renderer: &str) -> Option<String> {
        let measure = self.shared.measure.lock().take()?;
        let snapshot = self.handle.snapshot();
        let me = snapshot.mes.get(measure.me)?;
        let window = match me.window {
            Some(OutputWindowState { open: true, display: Some(display), .. }) => format!("output window fullscreen on display {}", display.0),
            Some(OutputWindowState { open: true, .. }) => "output window".into(),
            _ => "no output window".into(),
        };
        let pace = me.view.pace.as_secs_f64();
        let about = format!("{} {}x{}, {:.1} ms a frame ({:.0}/s), {}, {}", me.name, me.size.0, me.size.1, pace * 1000.0, 1.0 / pace.max(1e-6), window, renderer);
        Some(measure.report(&about))
    }
}

impl Drop for Switcher {
    /// The loop ends: the state is written, the MEs close their outputs.
    fn drop(&mut self) {
        self.shared.quit.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The show clock's thread, unless ME `leader` advances it.
fn start_clock(config: &Config, clock: &Arc<Clock>, leader: Option<usize>) -> Option<ClockThread> {
    if let Some(me) = leader {
        log::info!("clock: from ME {}", config.mes[me].name);
        return None;
    }
    log::info!("clock: its own, {} fps", config.frame_rate);
    Some(ClockThread::start(clock, config.frame_rate))
}

/// A measuring run neither uses nor changes what was on air; `--fresh` forgets it.
fn prepare_state(config: &Config, show: &Show) {
    if config.measure.is_some() {
        show.state.start_measuring();
    } else {
        show.state.stop_measuring();
    }
    if config.startup == Startup::Fresh {
        show.state.forget_last();
    }
}

/// The ME that advances the show clock (None: a clock thread does): the one show.json names, the only one, else
/// the first with a DeckLink output.
fn leader_me(config: &Config) -> Result<Option<usize>, String> {
    let specs = &config.mes;
    Ok(match &config.reference {
        Some(Reference::Internal) => None,
        Some(Reference::Me(name)) => Some(specs.iter().position(|spec| spec.name == *name).ok_or(format!("reference: no ME {}", name))?),
        None if specs.len() == 1 => Some(0),
        None => specs.iter().position(|spec| spec.routes.iter().any(|route| route.open && matches!(route.sink, Sink::DeckLink(_)))),
    })
}

/// The MEs started, and what the loop needs of them.
struct StartedMes {
    slots: Vec<MeSlot>,
    infos: Vec<MeInfo>,
    /// every ME's routes, the window routes on as the windows open
    routes: Vec<Route>,
}

fn start_mes(config: &Config, show: &Show, ports: &Ports, clock: &Arc<Clock>, leader: Option<usize>) -> Result<StartedMes, String> {
    let mut started = StartedMes { slots: vec![], infos: vec![], routes: config.mes.iter().flat_map(|spec| spec.routes.iter().cloned()).collect() };
    for (reader, spec) in config.mes.iter().cloned().enumerate() {
        let settings = MeSettings {
            transition_rate: config.transition_rate,
            automix: config.automix,
            frame_rate: spec.config.frame_rate.unwrap_or(config.frame_rate),
            vsync: config.vsync,
            show: show.for_me(),
            clock: clock.clone(),
            clock_role: if leader == Some(reader) { ClockRole::Leader } else { ClockRole::Follower },
            reader,
        };
        let fps = settings.frame_rate;
        let own_frame_rate = spec.config.frame_rate.is_some();
        let name = spec.name.clone();
        let window_off = spec.routes.iter().any(|route| route.sink == Sink::Window && !route.open);
        let handle = me::start(spec, ports.gl, settings, ports.outputs.clone()).map_err(|e| format!("ME {}: {}", name, e))?;
        let open = handle.window.is_some() && !window_off;
        for route in started.routes.iter_mut().filter(|route| route.sink == Sink::Window && route.me == handle.name) {
            route.open = open;
        }
        let window = OutputWindowState { open: open && config.window_mode == WindowMode::Windows, has: handle.window.is_some(), display: handle.window.and_then(|w| w.display) };
        handle.send(Cmd::Me(MeCommand::Brightness { brightness: show.state.brightness(&handle.name) }));
        started.infos.push(MeInfo { name: handle.name.clone(), frames: handle.frames.clone(), window: handle.window, window_open: open, frame_rate: fps });
        started.slots.push(MeSlot { me: Some(handle), frame_rate: fps, own_frame_rate, window });
    }
    Ok(started)
}

/// A measuring run on the ME with the largest picture, with an output window: as demanding as it gets.
fn start_measuring(asked: &measure::Settings, config: &Config, show: &Show, ports: &Ports, infos: &[MeInfo]) -> Result<Measure, String> {
    let me = (0..infos.len()).max_by_key(|&i| infos[i].frames.width as i64 * infos[i].frames.height as i64).unwrap_or(0);
    if config.window_mode == WindowMode::Windows && infos[me].window.is_none() {
        ports.windows.window(me, WindowCommand::Show { open: true, place: None });
    }
    let scenes: Vec<_> = show.catalog.scenes().iter().filter(|scene| !show.sources.is_timeline(scene)).cloned().collect();
    Measure::new(me, measure::Settings { each: asked.each, only: asked.only.clone() }, &scenes)
}
