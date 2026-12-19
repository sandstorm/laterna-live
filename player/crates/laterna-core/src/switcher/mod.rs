//! The switcher: a show's MEs, its clock and the one loop that carries out every `Command` and publishes the
//! `Snapshot`. `Switcher::start` starts them; control surfaces hold a `Handle`; dropping the `Switcher` ends it all,
//! the outputs closed and the state written.
//!
//! The loop runs on a thread of its own: it waits for commands, and publishes the snapshot after each batch, at
//! least every PUBLISH. It also keeps what was on air in the state, reloads shader folders that changed, and runs a
//! measuring run (`measure`). Routings and the DeckLink setup wait for every ME, so they run on threads of their
//! own (`routing`, `setup`). Windows are another thread's (`Windows` port): it is asked, and answers with commands.

pub mod measure;
mod routing;
pub mod setup;
mod watchdog;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use laterna_base_gl::ShareGroup;
use parking_lot::Mutex;
use serde_json::Value;

use crate::clock::{Clock, ClockThread};
use crate::command::{Command, ControllerView, MeCommand, MeId, OutputCommand, Reply, RouteAnswer, RouteRequest, SceneId, ShowCommand, ValueCommand, WindowCommand};
use crate::handle::{self, Handle, Owner};
use crate::me::{self, Cmd, Frames, MeHandle, MeSettings, MeSpec};
use crate::output::{OutputFactory, Windows};
use crate::route::{Route, Sink};
use crate::show::Show;
use crate::snapshot::{MeSnapshot, OutputWindow, OutputsView, SceneInfo, SetupView, Snapshot};
use crate::store::ConfigStore;
use measure::{Measure, Next};
use routing::Routing;
pub use setup::Wizard;
use watchdog::{Watchdog, Watched};

/// How often the snapshot is published at least (the control surfaces' pace).
const PUBLISH: Duration = Duration::from_millis(30);

/// How the show runs.
pub struct Config {
    pub mes: Vec<MeSpec>,
    /// what drives the show clock: "internal", an ME's name, or None (the ME with a DeckLink output, else the
    /// internal clock; with one ME that ME)
    pub clock: Option<String>,
    /// the show's frame rate (the internal clock, the MEs without one of their own)
    pub fps: f64,
    /// swaps of the output windows wait for the display
    pub vsync: bool,
    /// AUTO / FTB duration in seconds
    pub rate: f64,
    /// every ME starts with automix on
    pub automix: bool,
    /// program, preview and SEL as they were when the show last ran (else: black, the first scene on preview)
    pub restore: bool,
    /// a scene saved in the editor reloads on air too (else only on preview)
    pub reload_on_air: bool,
    /// the multiview window floats above other windows
    pub on_top: bool,
    /// there are windows (the multiview, output windows)
    pub multiview: bool,
    /// every scene on air in turn, measured (`measure`); the operator's ME commands are ignored while it runs
    pub measure: Option<measure::Settings>,
}

/// What the switcher works with besides the show.
pub struct Ports {
    pub outputs: Arc<dyn OutputFactory>,
    /// where the routing, the frame rate and the MEs are saved (None: changes last until the end)
    pub config: Option<Arc<dyn ConfigStore>>,
    pub windows: Arc<dyn Windows>,
    /// the DeckLink setup (None: there is none)
    pub wizard: Option<Wizard>,
    /// the log's newest lines, for the snapshot
    pub log: fn(usize) -> Vec<String>,
    /// the MEs share their frames' textures with this group (the multiview's context)
    pub gl: ShareGroup,
}

/// An ME as the window side needs it.
pub struct MeInfo {
    pub name: String,
    pub frames: Arc<Frames>,
    /// its output window as configured: (display, fullscreen)
    pub window: Option<(Option<usize>, bool)>,
    /// its output window opens at the start
    pub window_open: bool,
    /// its frame rate at the start
    pub fps: f64,
}

/// Why the switcher wants to end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ending {
    /// the measuring run is done
    Measured,
    /// the MEs changed: start again with them
    Restart,
}

pub struct Switcher {
    handle: Handle,
    mes: Vec<MeInfo>,
    senders: Vec<Sender<Cmd>>,
    shared: Arc<Shared>,
    /// counts the window side's frames (`alive`), for the watchdog
    alive: Arc<AtomicU64>,
    thread: Option<JoinHandle<()>>,
}

/// Between the `Switcher` and its loop.
#[derive(Default)]
struct Shared {
    quit: AtomicBool,
    ending: Mutex<Option<Ending>>,
    measure: Mutex<Option<Measure>>,
}

impl Switcher {
    /// Starts the clock, the MEs (their outputs open) and the loop; returns once the first snapshot is published.
    pub fn start(config: Config, show: Show, ports: Ports) -> Result<Switcher, String> {
        if config.mes.is_empty() {
            return Err("no MEs".into());
        }
        show.state.measuring.store(config.measure.is_some(), Ordering::Relaxed);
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
            for r in routes.iter_mut().filter(|r| r.sink == Sink::Window && r.me == h.name) {
                r.on = open;
            }
            windows.push(OutputWindow { open: open && config.multiview, has: h.window.is_some(), display: h.window.and_then(|w| w.0) });
            h.send(Cmd::Me(MeCommand::Brightness(show.state.brightness(&h.name) as f32)));
            infos.push(MeInfo { name: h.name.clone(), frames: h.frames.clone(), window: h.window, window_open: open, fps });
            handles.push(h);
        }
        let shared = Arc::new(Shared::default());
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
        let mut watched: Vec<Watched> = handles.iter().map(|h| Watched { name: h.name.clone(), mark: h.frames.mark.clone(), view: Some(h.view.clone()) }).collect();
        watched.push(Watched { name: "commands".into(), mark: mark.clone(), view: None });
        if config.multiview {
            watched.push(Watched { name: "multiview".into(), mark: alive.clone(), view: None });
        }
        let senders = handles.iter().map(|h| h.sender()).collect();
        let fps = infos.iter().map(|i| i.fps).collect();
        let mut desk = Desk {
            show_mes: ports.config.as_ref().and_then(|c| c.mes()),
            reload_on_air: config.reload_on_air,
            on_top: config.on_top,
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
            windows,
            displays: vec![],
            controller: Default::default(),
            active: 0,
            published: Instant::now(),
            shared: shared.clone(),
            mark,
            watchdog: Some(watchdog::start(watched)),
        };
        desk.publish();
        let thread = std::thread::Builder::new().name("switcher".into()).spawn(move || desk.run()).map_err(|e| e.to_string())?;
        Ok(Switcher { handle, mes: infos, senders, shared, alive, thread: Some(thread) })
    }

    pub fn handle(&self) -> Handle {
        self.handle.clone()
    }

    /// The MEs, in the show's order (they do not change while it runs).
    pub fn mes(&self) -> &[MeInfo] {
        &self.mes
    }

    /// ME `me` presents to this window from now on (None: the window is hidden).
    pub fn present_window(&self, me: usize, surface: Option<Arc<me::OutSurface>>) {
        if let Some(tx) = self.senders.get(me) {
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
        let mut m = self.shared.measure.lock().take()?;
        let s = self.handle.snapshot();
        let me = s.mes.get(m.me)?;
        let window = match me.window {
            Some(OutputWindow { open: true, display: Some(d), .. }) => format!("output window fullscreen on display {}", d),
            Some(OutputWindow { open: true, .. }) => "output window".into(),
            _ => "no output window".into(),
        };
        let pace = me.view.pace_ms;
        let about = format!("{} {}x{}, {:.1} ms a frame ({:.0}/s), {}, {}", me.name, me.size.0, me.size.1, pace, 1000.0 / pace.max(0.001), window, renderer);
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

/// The loop's side: everything it carries out the commands on.
struct Desk {
    config: Config,
    ports: Ports,
    show: Show,
    owner: Owner,
    /// field order = drop order: the MEs before the clock they may wait for
    mes: Vec<MeHandle>,
    /// per ME: its frame rate now, and whether it has one of its own (the show's does not change it)
    fps: Vec<f64>,
    own_fps: Vec<bool>,
    clock: Arc<Clock>,
    clock_thread: Option<ClockThread>,
    routing: Arc<Routing>,
    /// per ME: its output window
    windows: Vec<OutputWindow>,
    /// the displays connected now
    displays: Vec<String>,
    controller: ControllerView,
    /// the ME control surfaces act on
    active: usize,
    reload_on_air: bool,
    on_top: bool,
    /// the MEs as configured (`OutputsView::show_mes`)
    show_mes: Option<Value>,
    published: Instant,
    shared: Arc<Shared>,
    /// counts the loop's rounds, for the watchdog
    mark: Arc<AtomicU64>,
    watchdog: Option<Watchdog>,
}

impl Desk {
    fn run(&mut self) {
        while !self.shared.quit.load(Ordering::Relaxed) {
            self.mark.fetch_add(0x100, Ordering::Relaxed);
            let first = self.owner.wait(PUBLISH.saturating_sub(self.published.elapsed()));
            let commands: Vec<Command> = first.into_iter().chain(self.owner.commands()).collect();
            let asked = !commands.is_empty();
            let measuring = self.shared.measure.lock().is_some();
            for c in commands {
                // a measuring run alone switches
                if measuring && matches!(c, Command::Me(..)) {
                    continue;
                }
                self.command(c);
            }
            self.measure_step();
            // what is on air is kept, also when it changed without a command (automix, a script)
            for h in &self.mes {
                let on = h.view.lock().on();
                if let Some(on) = on {
                    self.show.state.set_last_on(&h.name, on);
                }
            }
            // shader folders reload like a save in the editor
            for id in self.show.changed_shaders() {
                self.route_saved(&id);
            }
            if asked || self.published.elapsed() >= PUBLISH {
                self.publish();
            }
        }
        self.close();
    }

    /// The watchdog first; the state written; the MEs' outputs closed; the clock last (an ME that follows it waits
    /// for its ticks).
    fn close(&mut self) {
        self.watchdog = None;
        self.show.state.flush();
        log::info!("quitting: closing the outputs");
        self.mes.clear();
        log::info!("outputs closed");
        self.clock_thread = None;
    }

    fn command(&mut self, c: Command) {
        match c {
            Command::Me(MeId(me), c) => self.me_command(me, c),
            Command::Values(id, c) => self.values(id, c),
            Command::Outputs(c) => self.outputs_command(c),
            Command::Show(c) => self.show_command(c),
        }
    }

    fn me_command(&mut self, me: usize, c: MeCommand) {
        let Some(h) = self.mes.get(me) else { return log::warn!("no ME {}", me) };
        if let MeCommand::Brightness(v) = &c {
            self.show.state.set_brightness(&h.name, *v as f64);
        }
        h.send(Cmd::Me(c));
    }

    /// A scene's control values: kept in the state, sent to its running sources.
    fn values(&mut self, id: SceneId, c: ValueCommand) {
        let (controls, id) = (&self.show.controls, id.as_str());
        match c {
            ValueCommand::Set { name, value } => controls.set_param(id, &name, value),
            ValueCommand::Hue { name, pos } => controls.set_hue(id, &name, pos),
            ValueCommand::Follow { name, follow } => {
                if let Err(e) = controls.set_follow(id, &name, &follow) {
                    log::warn!("{}: {}", id, e);
                }
            }
            ValueCommand::NextFollow { name } => controls.next_anim(id, &name),
            ValueCommand::StorePreset(k) => controls.store_preset(id, k),
            ValueCommand::RecallPreset(k) => controls.recall_preset(id, k),
            ValueCommand::Reset => controls.reset(id),
            ValueCommand::Randomize => controls.randomize(id),
            ValueCommand::Live { param, value } => {
                // live in the scene's copies on every ME (on air only when saves reload on air too)
                for h in &self.mes {
                    h.send(Cmd::Edit { scene: id.to_string(), param: param.clone(), value: value.clone(), on_air: self.reload_on_air });
                }
            }
        }
    }

    fn outputs_command(&mut self, c: OutputCommand) {
        let n = self.mes.len();
        let o = self.routing.clone();
        match c {
            OutputCommand::Route(req, reply) => {
                let answer = |e: String| RouteAnswer { error: Some(e), ..Default::default() };
                if o.setup.running() {
                    return reply.send(answer("the DeckLink setup is running".into()));
                }
                let names: Vec<String> = o.mes.iter().map(|m| m.0.clone()).collect();
                match routing::plan(&req, &names, &self.windows, self.displays.len()) {
                    Ok(plan) => self.route(req, plan, reply),
                    Err(e) => reply.send(answer(e)),
                }
            }
            OutputCommand::Identify(asks) => {
                for h in &self.mes {
                    h.send(Cmd::Identify(asks.clone()));
                }
            }
            OutputCommand::Retry(reply) => {
                if o.setup.running() {
                    return reply.send(Err("the DeckLink setup is running".into()));
                }
                // (waits for every ME)
                std::thread::spawn(move || reply.send(me::retry_outputs(&o.mes)));
            }
            OutputCommand::ShowFps(fps) => self.set_show_fps(fps),
            OutputCommand::Window(MeId(i), w) if i < n => self.ports.windows.window(i, w),
            OutputCommand::Window(..) => {}
            OutputCommand::WindowShown(MeId(i), open) => {
                if let Some(w) = self.windows.get_mut(i) {
                    w.open = open;
                    w.has |= open;
                }
            }
            OutputCommand::Displays(d) => self.displays = d,
            OutputCommand::OnTop(on) => {
                self.on_top = on;
                self.ports.windows.on_top(on);
                log::info!("{}", if on { "multiview: always on top" } else { "multiview: normal window" });
            }
            OutputCommand::DisplayRate(MeId(i)) if i < n => self.ports.windows.display_rate(i, self.fps[i]),
            OutputCommand::ShowRate(MeId(i)) if i < n => self.show_rate(i),
            OutputCommand::DisplayRate(_) | OutputCommand::ShowRate(_) => {}
            OutputCommand::Setup(req, reply) => {
                // (an answer to the wizard waits for its next question)
                std::thread::spawn(move || reply.send(setup::request(&o, req)));
            }
        }
    }

    /// A routing request: the windows as planned at once (what the next snapshot shows), applied on a
    /// thread of its own (it waits for every ME), then the windows opened or closed and the frame rate set.
    fn route(&mut self, req: RouteRequest, plan: routing::Plan, reply: Reply<RouteAnswer>) {
        let before = self.windows.clone();
        if let Some(w) = &plan.windows {
            self.windows = w.clone();
        }
        let (o, show) = (self.routing.clone(), self.owner.handle());
        std::thread::spawn(move || {
            let mut answer = routing::put_routes(&o, &plan.routes, &plan.configs);
            if answer.error.is_none() || answer.partly {
                for (i, w) in plan.windows.iter().flatten().enumerate() {
                    if (w.open, w.display) != (before[i].open, before[i].display) {
                        show.send(Command::Outputs(OutputCommand::Window(MeId(i), WindowCommand::Show { open: w.open, display: w.display.filter(|_| w.has) })));
                    }
                }
                if let Some(fps) = req.fps {
                    show.send(Command::Outputs(OutputCommand::ShowFps(fps)));
                    if let Err(e) = routing::save_fps(&o, fps) {
                        answer = RouteAnswer { error: Some(e), partly: true, saved: false };
                    }
                }
            }
            reply.send(answer);
        });
    }

    /// The show runs at this rate from now on: its internal clock, the MEs without a rate of their own (one with a
    /// DeckLink card keeps the card's), and the displays their output windows are fullscreen on.
    fn set_show_fps(&mut self, fps: f64) {
        self.config.fps = fps;
        if self.clock_thread.take().is_some() {
            self.clock_thread = Some(ClockThread::start(&self.clock, fps));
        }
        log::info!("the show runs at {} fps", fps);
        for (i, h) in self.mes.iter().enumerate().filter(|(i, _)| !self.own_fps[*i]) {
            self.fps[i] = fps;
            h.send(Cmd::Fps(fps));
            self.ports.windows.fps(i, fps);
        }
    }

    /// The show runs at the refresh rate of ME `i`'s output display until it ends.
    fn show_rate(&mut self, i: usize) {
        let hz = self.ports.windows.refresh_hz(i).round();
        if hz < 1.0 {
            return;
        }
        if self.clock_thread.is_some() {
            return log::info!("the show has an internal clock: its frame rate is set on the Outputs page");
        }
        self.config.fps = hz;
        // an ME with a DeckLink card keeps the card's rate
        for (k, h) in self.mes.iter().enumerate() {
            self.fps[k] = hz;
            h.send(Cmd::Fps(hz));
        }
        log::info!("the show runs at {} fps until it ends", hz);
    }

    fn show_command(&mut self, c: ShowCommand) {
        let show = self.show.clone();
        match c {
            ShowCommand::Rescan => match show.catalog.rescan() {
                Ok(n) => log::info!("rescan: {} scenes", n),
                Err(e) => log::warn!("rescan: {}", e),
            },
            ShowCommand::SceneSaved(id) => self.route_saved(id.as_str()),
            ShowCommand::Layout(l) => show.state.set_layout(l),
            ShowCommand::Role(id, role) => show.state.change(|s| s.set_role(id.as_str(), role)),
            ShowCommand::Beat(b) => show.controls.beat(b),
            ShowCommand::Select(id) => show.state.set_sel(id.map(|i| i.0)),
            ShowCommand::ActiveMe(MeId(i)) => {
                if let Some(h) = self.mes.get(i) {
                    self.active = i;
                    log::info!("active ME: {}", h.name);
                }
            }
            ShowCommand::Layer(MeId(i), n) => {
                if let Some(h) = self.mes.get(i) {
                    show.state.set_layer(&h.name, n);
                }
            }
            ShowCommand::ReloadOnAir(on) => {
                self.reload_on_air = on;
                log::info!("{}", if on { "saving in the editor reloads the patch on air too" } else { "saving in the editor reloads the patch on preview only" });
            }
            ShowCommand::Mes(mes, reply) => {
                let r = routing::save_mes(&self.routing, &show.state, &mes);
                if r.is_ok() {
                    *self.shared.ending.lock() = Some(Ending::Restart);
                }
                reply.send(r);
            }
            ShowCommand::Controller(c) => self.controller = c,
        }
    }

    /// A saved scene (its id) goes to every ME.
    fn route_saved(&self, id: &str) {
        for h in &self.mes {
            h.send(Cmd::Saved(if self.reload_on_air { format!("pgm:{}", id) } else { id.to_string() }));
        }
    }

    /// A measuring run's next move.
    fn measure_step(&mut self) {
        let snapshot = self.owner.handle().snapshot();
        let next = match self.shared.measure.lock().as_mut() {
            Some(m) => (m.me, m.step(&snapshot)),
            None => return,
        };
        match next {
            (_, Next::Wait) => {}
            (me, Next::Command(c)) => self.me_command(me, c),
            (_, Next::Say(s)) => log::info!("{}", s),
            (_, Next::Done) => *self.shared.ending.lock() = Some(Ending::Measured),
        }
    }

    /// The snapshot of everything as it is now.
    fn publish(&mut self) {
        self.published = Instant::now();
        let show = &self.show;
        let scenes = show.catalog.scenes();
        let per_frame = show.state.per_frame();
        let groups = show.catalog.groups();
        let info = scenes
            .iter()
            .map(|e| SceneInfo {
                kind: show.sources.loader().kind(&e.file),
                params: show.controls.param_defs(&e.id),
                params_known: show.controls.params_known(&e.id),
                follow_values: show.controls.follow_values(&e.id),
                hues: show.controls.hues(&e.id),
                restart: per_frame.restart(e, groups),
                note: show.sources.note(&e.id),
                cost: show.costs.get(&e.id),
            })
            .collect();
        let mes = self
            .mes
            .iter()
            .enumerate()
            .map(|(i, h)| MeSnapshot {
                name: h.name.clone(),
                size: (h.frames.width, h.frames.height),
                view: h.view.lock().clone(),
                layer: show.state.layer(&h.name),
                window: self.windows.get(i).copied(),
            })
            .collect();
        let o = &self.routing;
        self.owner.publish(Snapshot {
            mes,
            active: self.active,
            groups: groups.to_vec(),
            info,
            per_frame,
            beat: show.beat.view(),
            log: (self.ports.log)(40),
            reload_on_air: self.reload_on_air,
            on_top: self.on_top,
            multiview: self.config.multiview,
            outputs: OutputsView {
                routes: o.routes.lock().clone(),
                displays: self.displays.clone(),
                fps: self.config.fps,
                show_mes: self.show_mes.clone(),
                setup: o.wizard.map(|_| SetupView { running: o.setup.running(), off_air: o.setup.off_air() }),
            },
            controller: self.controller.clone(),
            scenes,
            state: show.state.shared(),
        });
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::KeyCommand;
    use crate::me::MeConfig;
    use crate::output::NoWindows;
    use crate::show_config::ShowConfig;
    use crate::store::testing::MemoryConfig;
    use crate::testing::{recording_outputs, test_show};
    use laterna_base_gl::{self as gl, OffscreenGlContext};
    use serde_json::json;

    fn me(name: &str) -> MeSpec {
        MeSpec { name: name.into(), config: MeConfig { width: Some(32), height: Some(18), keys: Some(2), ..Default::default() }, routes: vec![], window: None }
    }

    /// A switcher of one ME "A" over the test show, its config kept in memory.
    fn start(gl: &OffscreenGlContext) -> (Switcher, Arc<MemoryConfig>) {
        let (show, _) = test_show();
        let saved = Arc::new(MemoryConfig::new(ShowConfig { mes: vec![me("A")], groups: show.catalog.groups().to_vec(), fps: None, clock: None, on_top: None, keep_display_mode: false }));
        let config = Config { mes: vec![me("A")], clock: None, fps: 30.0, vsync: false, rate: 0.2, automix: false, restore: false, reload_on_air: false, on_top: false, multiview: false, measure: None };
        let ports = Ports { outputs: Arc::new(recording_outputs), config: Some(saved.clone()), windows: Arc::new(NoWindows), wizard: None, log: |_| vec![], gl: gl.share_group() };
        (Switcher::start(config, show, ports).unwrap(), saved)
    }

    /// Waits (20 s at most) until the snapshot shows `ok`.
    fn until(h: &Handle, what: &str, ok: impl Fn(&Snapshot) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !ok(&h.snapshot()) {
            assert!(Instant::now() < end, "{}: {:?}", what, h.snapshot().mes[0].view);
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn rows(s: &Snapshot) -> (Option<String>, Option<String>) {
        let v = &s.mes[0].view;
        (v.pgm.as_ref().map(|p| p.0.clone()), v.pvw.as_ref().map(|p| p.0.clone()))
    }

    fn id(s: &str) -> SceneId {
        SceneId(format!("video/{}", s))
    }

    /// Cue, CUT and AUTO as on an ATEM: after a take the old program sits on preview.
    #[test]
    fn cue_cut_auto() {
        let _gl = gl::TEST_LOCK.lock();
        let gl = OffscreenGlContext::new(16, 16).unwrap();
        let (sw, _) = start(&gl);
        let h = sw.handle();
        let some = |s: &str| Some(format!("video/{}", s));
        h.send(Command::Me(MeId(0), MeCommand::Cue(id("01-red"))));
        until(&h, "cued", |s| rows(s).1 == some("01-red"));
        h.send(Command::Me(MeId(0), MeCommand::Cut));
        until(&h, "cut", |s| rows(s).0 == some("01-red"));
        h.send(Command::Me(MeId(0), MeCommand::Cue(id("02-glow"))));
        until(&h, "cued", |s| rows(s).1 == some("02-glow") && s.mes[0].view.loading.is_empty());
        h.send(Command::Me(MeId(0), MeCommand::Auto));
        until(&h, "auto", |s| rows(s) == (some("02-glow"), some("01-red")));
    }

    /// A key armed from the grid and taken with the next CUT; the active ME and its layer are the switcher's.
    #[test]
    fn keys_and_the_active_me() {
        let _gl = gl::TEST_LOCK.lock();
        let gl = OffscreenGlContext::new(16, 16).unwrap();
        let (sw, _) = start(&gl);
        let h = sw.handle();
        h.send(Command::Me(MeId(0), MeCommand::Key(1, KeyCommand::Arm(id("03-lt-key")))));
        until(&h, "armed", |s| s.mes[0].view.keys.get(1).is_some_and(|k| k.tie && k.src.as_deref() == Some("video/03-lt-key")));
        h.send(Command::Me(MeId(0), MeCommand::Cut));
        until(&h, "on air", |s| s.mes[0].view.keys[1].on);
        h.send(Command::Show(ShowCommand::Layer(MeId(0), 2)));
        h.send(Command::Show(ShowCommand::ActiveMe(MeId(5))));
        until(&h, "layer", |s| s.mes[0].layer == 2 && s.active == 0);
    }

    /// Values are kept per scene; a preset brings them back.
    #[test]
    fn values_and_presets() {
        let _gl = gl::TEST_LOCK.lock();
        let gl = OffscreenGlContext::new(16, 16).unwrap();
        let (sw, _) = start(&gl);
        let h = sw.handle();
        let glow = id("02-glow");
        let level = |s: &Snapshot| s.state.params.get(glow.as_str()).and_then(|v| v.get("level")).cloned();
        let set = |v: f64| h.send(Command::Values(glow.clone(), ValueCommand::Set { name: "level".into(), value: json!(v) }));
        set(0.5);
        until(&h, "set", |s| level(s) == Some(json!(0.5)));
        h.send(Command::Values(glow.clone(), ValueCommand::StorePreset(1)));
        set(0.9);
        until(&h, "set again", |s| level(s) == Some(json!(0.9)));
        h.send(Command::Values(glow.clone(), ValueCommand::RecallPreset(1)));
        until(&h, "recalled", |s| level(s) == Some(json!(0.5)));
    }

    /// New MEs are saved, and the switcher asks to start again with them; the show's frame rate is the snapshot's.
    #[test]
    fn new_mes_restart_it() {
        let _gl = gl::TEST_LOCK.lock();
        let gl = OffscreenGlContext::new(16, 16).unwrap();
        let (sw, saved) = start(&gl);
        let h = sw.handle();
        assert!(h.snapshot().outputs.show_mes.is_some());
        h.send(Command::Outputs(OutputCommand::ShowFps(25.0)));
        until(&h, "fps", |s| s.outputs.fps == 25.0);
        assert_eq!(sw.ending(), None);
        let (tx, rx) = std::sync::mpsc::channel();
        let mes = json!({"mes": [{"name": "A"}, {"name": "B"}]});
        h.send(Command::Show(ShowCommand::Mes(mes.clone(), Reply(tx))));
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), Ok(()));
        assert_eq!(saved.saved().mes, Some(mes));
        assert_eq!(sw.ending(), Some(Ending::Restart));
    }
}
