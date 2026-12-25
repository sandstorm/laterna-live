//! `Switcher`: starts the clock, the MEs and the command loop, and is what the window side holds.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use laterna_show_types::time::ShowSeconds;
use laterna_show_mixing::MeCommand;
use laterna_show_types::ids::{MeId, SceneId};
use laterna_core::api::handle::{self, SwitcherHandle};
use laterna_core::show::catalog::Catalog;
use laterna_core::show::config::Reference;
use laterna_core::show::costs::Costs;
use laterna_core::show::output_window::{OutputWindow, WindowId};
use laterna_core::show::route::{self, first_window, Route, Sink};
use laterna_core::show::published::Published;
use laterna_core::show::settings::{Startup, WindowMode};
use laterna_core::show::state::State;
use parking_lot::Mutex;

use crate::clock::{Clock, ClockRole, ClockThread};
use crate::me::{self, Cmd, MeReads, MeSettings};
use crate::multiview::{self, Captured, MultiviewHandle, MultiviewSettings};
use crate::outputs::{self, OutputPorts, OutputsCmd, PresentedWindow, Presenter, PresentedWindows};
use crate::controls::Controls;
use crate::playing::beat::{Beat, MusicBeat};
use laterna_show_music::{Music, PlayingMusic};
use crate::playing::songs::Songs;
use crate::playing::Playing;
use crate::sound::{SoundReads, SoundStatus};
use crate::source::registry::SourceRegistry;
use crate::source::{ShaderWatch, TrackReads};
use super::config::{Config, Ending, MeInfo, Ports};
use super::desk::Desk;
use super::automix::new_automix;
use super::me_slot::MeSlot;
use super::operator::OperatorSettings;
use super::show_clock::ShowClock;
use super::measure::{self, Measure};
use super::routing::Routing;
use super::song_finder::{SongFinder, LOOK_AGAIN};
use laterna_show_timeline::{PlayingTimelines, Timelines};
use super::watchdog::Watchdog;

/// How long a thread may take to let go of a window (a frame, unless it hangs).
const RELEASE_WAIT: Duration = Duration::from_secs(1);

pub struct Switcher {
    handle: SwitcherHandle,
    shared: Arc<Shared>,
    clock: Arc<Clock>,
    /// Counts the main thread's rounds (`alive`), for the watchdog.
    main_thread_frames: Arc<AtomicU64>,
    /// for the threads the window side starts beside it
    sound: SoundReads,
    /// the running sources, for tests
    #[cfg(test)]
    pub(super) sources: Arc<SourceRegistry>,
    thread: Option<JoinHandle<()>>,
}

/// Between the `Switcher` and its loop.
#[derive(Default)]
pub(super) struct Shared {
    pub(super) quit: AtomicBool,
    pub(super) ending: Mutex<Option<Ending>>,
    pub(super) measure: Mutex<Option<Measure>>,
    /// the MEs as the window side needs them
    pub(super) mes: Mutex<Vec<MeInfo>>,
    /// the threads that present to the windows, and the windows they find
    pub(super) presenters: Mutex<Vec<Presenter>>,
    pub(super) presented_windows: Arc<PresentedWindows>,
    /// the multiview's thread, for captures (None: it did not start)
    pub(super) multiview: Mutex<Option<Sender<multiview::Cmd>>>,
}

impl Switcher {
    /// Starts the show of `catalog`: the clock, the MEs and the multiview (their outputs open) and the loop; returns once the first snapshot is published.
    pub fn start(config: Config, catalog: Arc<Catalog>, ports: Ports) -> Result<Switcher, String> {
        if config.mes.is_empty() {
            return Err("no MEs".into());
        }
        let state = Arc::new(State::load(ports.store.clone(), &catalog.scenes(), config.auto_restart_all)?);
        if config.startup == Startup::Fresh {
            state.forget_last();
        }
        let (clock, songs, costs) = (Arc::new(Clock::default()), Arc::new(Songs::default()), Arc::new(Costs::default()));
        let (playing_timelines, playing_music) = (Published::<PlayingTimelines>::default(), Published::<PlayingMusic>::default());
        let near_timelines = Published::<BTreeSet<SceneId>>::default();
        let beat_settings = state.read(|state| state.beat().cloned()).unwrap_or_default();
        let beat = Arc::new(Beat::with_music(beat_settings, MusicBeat { clock: clock.clone(), music: playing_music.reader(), songs: songs.clone() }));
        let sources = Arc::new(SourceRegistry::new(ports.sources.clone()));
        let controls = Controls::new(catalog.clone(), state.clone(), sources.clone(), beat.clone());
        sources.play_timelines(TrackReads { catalog: catalog.clone(), per_frame: state.per_frame_reader(), beat: beat.clone(), clock: clock.clone(), timelines: playing_timelines.reader(), songs: songs.clone(), loader: ports.sources.clone() });
        let playing = Playing { beat: beat.clone(), clock: clock.clone(), timelines: playing_timelines.reader(), near: near_timelines.reader(), music: playing_music.reader(), songs: songs.clone() };
        let sound = SoundReads { outputs: state.sound_outputs_reader(), playlist: state.playlist_reader(), playing, status: Arc::new(SoundStatus::default()) };
        let me_reads = MeReads { catalog: catalog.clone(), per_frame: state.per_frame_reader(), left: None, sources: sources.clone(), costs: costs.clone(), beat: beat.clone(), timelines: playing_timelines.reader() };
        let leader = leader_me(&config)?;
        let clock_thread = start_clock(&config, &clock, leader);
        let presented_windows = Arc::new(PresentedWindows::default());
        let started = start_mes(&config, (&state, &me_reads), &ports, &clock, leader, &presented_windows)?;
        let (handle, inbox) = handle::pair();
        let multiview = start_multiview(&config, &ports, &clock, &started.infos, &presented_windows, handle.clone());
        let mut presenters: Vec<Presenter> = started.slots.iter().flat_map(|slot| &slot.me).map(|me| me.presenter()).collect();
        presenters.extend(multiview.iter().map(MultiviewHandle::presenter));
        let shared = Arc::new(Shared {
            mes: Mutex::new(started.infos.clone()),
            presenters: Mutex::new(presenters.clone()),
            presented_windows,
            multiview: Mutex::new(multiview.as_ref().ok().map(MultiviewHandle::sender)),
            ..Default::default()
        });
        let mut routes: Vec<Route> = config.mes.iter().flat_map(|spec| spec.routes.iter()).chain(&config.multiview).cloned().collect();
        if let Some(asked) = config.measure.as_ref() {
            *shared.measure.lock() = Some(start_measuring(asked, &config, &me_reads, &started.infos, &mut routes)?);
            // (not saved: a measuring run changes nothing)
            outputs::apply_routes(&presenters, &routes)?;
        }
        let routing = Arc::new(Routing { presenters, routes: Arc::new(Mutex::new(routes)), surfaces: Arc::new(Mutex::new(config.surfaces.clone())), applying: Default::default(), config: ports.config.clone(), wizard: ports.wizard, setup: Default::default() });
        let main_thread_frames = Arc::new(AtomicU64::new(0));
        let operator = OperatorSettings { active_me: MeId(0), mode: Default::default(), editor_reload: config.editor_reload, edited_timeline: None, controller: Default::default(), displays: vec![], render_job: None, speed_editor_input: Default::default(), speed_editor: Default::default() };
        let timelines = Timelines::new(ports.timelines.clone());
        let music = Music::new(state.shared().music().clone(), songs.clone());
        let song_finder = SongFinder::start(ports.timelines.clone(), songs.clone(), LOOK_AGAIN);
        let mut desk = Desk {
            song_finder,
            show_mes: ports.config.as_ref().and_then(|config| config.mes()),
            clock: ShowClock::new(config.frame_rate, clock.clone(), leader, clock_thread),
            operator,
            config,
            ports,
            catalog,
            state,
            sources: sources.clone(),
            costs,
            controls,
            beat,
            songs,
            sound: sound.status.clone(),
            playing_timelines,
            near_timelines,
            shaders: ShaderWatch::default(),
            inbox,
            multiview,
            mes: started.slots,
            routing,
            routing_revision: Default::default(),
            windows: vec![],
            answers: Default::default(),
            published: Instant::now(),
            shared: shared.clone(),
            watchdog: Watchdog::new(main_thread_frames.clone()),
            timelines,
            music,
            playing_music,
            positions_kept: Instant::now(),
        };
        desk.find_timelines();
        desk.watch();
        desk.follow_windows();
        desk.publish();
        let thread = std::thread::Builder::new().name("switcher".into()).spawn(move || desk.run()).map_err(|e| e.to_string())?;
        Ok(Switcher { handle, shared, clock, main_thread_frames, sound, #[cfg(test)] sources, thread: Some(thread) })
    }

    pub fn handle(&self) -> SwitcherHandle {
        self.handle.clone()
    }

    /// What the sound reads of the show (`sound::start`).
    pub fn sound_reads(&self) -> SoundReads {
        self.sound.clone()
    }

    /// The show's tempo and sound levels, for whoever listens to the sound input.
    pub fn beat(&self) -> Arc<Beat> {
        self.sound.playing.beat.clone()
    }

    /// The show clock now, seconds.
    pub fn show_time(&self) -> ShowSeconds {
        self.clock.seconds()
    }

    /// The MEs, in the show's order (their number does not change while it runs; one may be started again with new
    /// settings).
    pub fn mes(&self) -> Vec<MeInfo> {
        self.shared.mes.lock().clone()
    }

    /// Window `window` is there: whichever thread its route names presents to it from now on.
    pub fn present_window(&self, id: WindowId, window: Arc<PresentedWindow>) {
        self.shared.presented_windows.put(id, window);
        for presenter in self.shared.presenters.lock().iter() {
            let _ = presenter.commands.send(OutputsCmd::Windows(None));
        }
    }

    /// Nobody presents to `windows` any more (until they are given to `present_window` again); returns once that is so.
    /// False: a thread did not answer in time (it may still hold one). Before a window goes, and for all of them before a
    /// display's mode changes: a thread that presents meanwhile can block, and with it every thread that uses GL and the
    /// window system.
    pub fn release_windows(&self, windows: &[WindowId]) -> bool {
        self.shared.presented_windows.remove(windows);
        let release = |presenter: &Presenter| {
            let (released, answer) = std::sync::mpsc::channel();
            // (a thread that has ended holds no window)
            presenter.commands.send(OutputsCmd::Windows(Some(released))).ok().map(|()| answer)
        };
        let waiting: Vec<_> = self.shared.presenters.lock().iter().filter_map(release).collect();
        let until = Instant::now() + RELEASE_WAIT;
        waiting.iter().all(|answer| answer.recv_timeout(until.saturating_duration_since(Instant::now())) != Err(RecvTimeoutError::Timeout))
    }

    /// The multiview as it is drawn next, also without an output that shows it. (Nothing comes if it cannot be drawn.)
    pub fn capture_multiview(&self) -> Receiver<Captured> {
        let (captured, answer) = std::sync::mpsc::channel();
        if let Some(multiview) = &*self.shared.multiview.lock() {
            let _ = multiview.send(multiview::Cmd::Capture(captured));
        }
        answer
    }

    /// The window side got through another round (the watchdog says when it no longer does).
    pub fn alive(&self) {
        self.main_thread_frames.fetch_add(0x100, Ordering::Relaxed);
    }

    /// The threads that present, for tests.
    #[cfg(test)]
    pub(super) fn presenters(&self) -> Vec<Presenter> {
        self.shared.presenters.lock().clone()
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
        let window = match first_window(&snapshot.outputs.routes, &me.name).filter(|(route, _)| route.open) {
            Some((_, window)) => window.fills().map_or("output window".into(), |display| format!("output window full screen on display {}", display.0 + 1)),
            None => "no output window".to_string(),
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
}

/// `reads`: what every ME reads of the show; what was on each is in `state`.
fn start_mes(config: &Config, (state, reads): (&State, &MeReads), ports: &Ports, clock: &Arc<Clock>, leader: Option<usize>, presented_windows: &Arc<PresentedWindows>) -> Result<StartedMes, String> {
    let mut started = StartedMes { slots: vec![], infos: vec![] };
    for (reader, spec) in config.mes.iter().cloned().enumerate() {
        let settings = MeSettings {
            transition_rate: config.transition_rate,
            frame_rate: spec.config.frame_rate.unwrap_or(config.frame_rate),
            vsync: config.vsync,
            show: MeReads { left: state.on_air(&spec.name), ..reads.clone() },
            clock: clock.clone(),
            clock_role: if leader == Some(reader) { ClockRole::Leader } else { ClockRole::Follower },
            reader,
            presented_windows: presented_windows.clone(),
        };
        let fps = settings.frame_rate;
        let own_frame_rate = spec.config.frame_rate.is_some();
        let name = spec.name.clone();
        let handle = me::start(spec, ports.gl, settings, ports.outputs.clone()).map_err(|e| format!("ME {}: {}", name, e))?;
        handle.send(Cmd::Me(MeCommand::Brightness { brightness: state.brightness(&handle.name) }));
        started.infos.push(MeInfo { name: handle.name.clone(), frames: handle.frames.clone() });
        started.slots.push(MeSlot { automix: new_automix(&handle.name, config.automix), me: Some(handle), frame_rate: fps, own_frame_rate });
    }
    Ok(started)
}

/// The multiview's thread. Without it (the error) the show runs all the same.
fn start_multiview(config: &Config, ports: &Ports, clock: &Arc<Clock>, mes: &[MeInfo], presented_windows: &Arc<PresentedWindows>, show: SwitcherHandle) -> Result<MultiviewHandle, String> {
    let settings = MultiviewSettings {
        frames: mes.iter().map(|me| me.frames.clone()).collect(),
        routes: config.multiview.clone(),
        ports: OutputPorts { make: ports.outputs.clone(), presented_windows: presented_windows.clone() },
        clock: clock.clone(),
        frame_rate: config.frame_rate,
        show,
    };
    multiview::start(ports.gl, settings).inspect_err(|e| log::warn!("multiview: {} (the MEs go on)", e))
}

/// A measuring run on the ME with the largest picture, with an output window (added to `routes`): as demanding as it gets.
fn start_measuring(asked: &measure::Settings, config: &Config, show: &MeReads, infos: &[MeInfo], routes: &mut Vec<Route>) -> Result<Measure, String> {
    let me = (0..infos.len()).max_by_key(|&i| infos[i].frames.width as i64 * infos[i].frames.height as i64).unwrap_or(0);
    let name = &infos[me].name;
    if config.window_mode == WindowMode::Windows && first_window(routes, name).is_none() {
        let window = OutputWindow::new(route::free_window(routes));
        routes.push(Route::program(Sink::Window(window), name));
    }
    let scenes: Vec<_> = show.catalog.scenes().iter().filter(|scene| !show.sources.is_timeline(scene)).cloned().collect();
    Measure::new(me, measure::Settings { each: asked.each, only: asked.only.clone() }, &scenes)
}
