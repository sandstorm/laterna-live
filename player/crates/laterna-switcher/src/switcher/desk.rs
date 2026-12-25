//! The command loop's side (`Desk`): everything it carries out commands on, in parts (`MeSlot`, `ShowClock`,
//! `Timelines`, `Music`, `OperatorSettings`, `Watchdog`), and its rounds.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use laterna_show_types::ids::{MeId, MeName, SceneId};
use laterna_core::api::answer::Answers;
use laterna_core::api::command::{Command, Inbound, OutputCommand, RouteAnswer, RoutingRevision, ShowCommand};
use laterna_core::api::handle::CommandInbox;
use laterna_core::ports::ShownWindow;
use laterna_core::show::settings::{ShowMode, WindowMode, NOT_IN_SETUP_MODE};
use parking_lot::Mutex;
use laterna_core::show::catalog::Catalog;
use laterna_core::show::config::ShowMes;
use laterna_core::show::costs::Costs;
use laterna_core::show::published::Published;
use laterna_core::show::state::State;

use crate::controls::Controls;
use crate::me::{Cmd, MeHandle, MeReads};
use crate::playing::beat::Beat;
use laterna_show_music::{Music, PlayingMusic};
use crate::playing::songs::Songs;
use crate::sound::SoundStatus;
use crate::source::registry::SourceRegistry;
use crate::source::ShaderWatch;
use crate::multiview::MultiviewHandle;
use super::config::{Config, Ending, Ports};
use super::me_slot::MeSlot;
use super::measure::Next;
use super::song_finder::SongFinder;
use super::operator::OperatorSettings;
use super::reported::Reported;
use super::routing::Routing;
use super::show_clock::ShowClock;
use super::switcher::Shared;
use laterna_show_timeline::{PlayingTimelines, Timelines};
use super::watchdog::Watchdog;

/// How often the snapshot is published at least (the controllers' pace).
pub(super) const PUBLISH: Duration = Duration::from_millis(30);

/// How often it is kept where the timelines are: as much is lost when the program crashes.
const KEEP_POSITIONS: Duration = Duration::from_secs(5);

/// The loop's side: everything it carries out the commands on.
pub(super) struct Desk {
    /// The switcher's config as started; `config.mes` follows the MEs started again with new settings (`start_me`).
    pub(super) config: Config,
    /// Where outputs, show.json, the windows, the wizard and the log are reached.
    pub(super) ports: Ports,
    /// The show's scenes.
    pub(super) catalog: Arc<Catalog>,
    /// What is kept between runs. This loop alone changes it: here, and through `controls`.
    pub(super) state: Arc<State>,
    /// The scenes' running sources, shared between the MEs.
    pub(super) sources: Arc<SourceRegistry>,
    /// What each scene costs, as the MEs report it.
    pub(super) costs: Arc<Costs>,
    /// The scenes' control values, presets and animations.
    pub(super) controls: Arc<Controls>,
    pub(super) beat: Arc<Beat>,
    /// The sound files of the timelines and the music player.
    pub(super) songs: Arc<Songs>,
    /// Between this loop and the sound: what is heard, tests, the monitor.
    pub(super) sound: Arc<SoundStatus>,
    /// The timelines as the threads that show and play them read them (`publish_timelines`).
    pub(super) playing_timelines: Published<PlayingTimelines>,
    /// Those that may play soon (`Playing::near`).
    pub(super) near_timelines: Published<BTreeSet<SceneId>>,
    /// Which shader folders changed on disk.
    pub(super) shaders: ShaderWatch,
    /// Commands in, snapshots out.
    pub(super) inbox: CommandInbox,
    /// The multiview's thread, or why it did not start. Field order = drop order: it reads the MEs' frames, so it ends
    /// before them, and they before the clock they may wait for.
    pub(super) multiview: Result<MultiviewHandle, String>,
    /// The MEs, in the show's order.
    pub(super) mes: Vec<MeSlot>,
    /// The show clock: its frame rate, who advances it.
    pub(super) clock: ShowClock,
    /// The show's timelines: what is in them, where they are, their locks.
    pub(super) timelines: Timelines,
    /// The show's one music player.
    pub(super) music: Music,
    /// What it plays, as the sound, the songs' loader and the beat read it (`publish_music`).
    pub(super) playing_music: Published<PlayingMusic>,
    /// Looks for the timelines' and the music player's sound files.
    pub(super) song_finder: SongFinder,
    /// When it was last kept where they and the music are.
    pub(super) positions_kept: Instant,
    /// The routes in effect and the threads that present, shared with the threads that apply routings and run the
    /// DeckLink setup. Made anew when an ME starts again.
    pub(super) routing: Arc<Routing>,
    /// Which routing is in effect (`RouteRequest::revision`).
    pub(super) routing_revision: RoutingRevision,
    /// The open windows as the `Windows` port was last asked to show them (`follow_windows`).
    pub(super) windows: Vec<ShownWindow>,
    /// The settings around the MEs (active ME, setup mode, editor reload).
    pub(super) operator: OperatorSettings,
    /// What the controllers, the main thread and a render last reported.
    pub(super) reported: Reported,
    /// The MEs as show.json has them, for Setup to edit (`OutputsView::show_mes`). `None` without a show.json.
    /// Read at the start and after the MEs were saved.
    pub(super) show_mes: Option<ShowMes>,
    /// The latest answers: set by the loop and by the threads it starts for routings, retries and the setup.
    pub(super) answers: Arc<Mutex<Answers>>,
    /// When the last snapshot was published; the next is due PUBLISH later at the latest.
    pub(super) published: Instant,
    /// Between the `Switcher` and this loop: quit, the ending, the measuring run, the MEs for the main thread.
    pub(super) shared: Arc<Shared>,
    /// What hangs: the MEs, this loop, the main thread.
    pub(super) watchdog: Watchdog,
}

impl Desk {
    /// The running ME `i`.
    pub(super) fn me(&self, id: MeId) -> Option<&MeHandle> {
        self.mes.get(id.index()).and_then(|slot| slot.me.as_ref())
    }

    /// What ME `me` reads of the show.
    pub(super) fn me_reads(&self, me: &MeName) -> MeReads {
        MeReads { catalog: self.catalog.clone(), per_frame: self.state.per_frame_reader(), left: self.state.on_air(me), sources: self.sources.clone(), costs: self.costs.clone(), beat: self.beat.clone(), timelines: self.playing_timelines.reader() }
    }

    /// The running MEs.
    pub(super) fn running_mes(&self) -> impl Iterator<Item = &MeHandle> {
        self.mes.iter().filter_map(|slot| slot.me.as_ref())
    }

    /// Watches the running MEs, this loop and (with windows) the main thread from now on.
    pub(super) fn watch(&mut self) {
        let windows = self.config.window_mode == WindowMode::Windows;
        let multiview = self.multiview.as_ref().ok().map(MultiviewHandle::mark);
        self.watchdog.watch(self.mes.iter().filter_map(|slot| slot.me.as_ref()), multiview, windows);
    }

    /// The loop: commands, the windows, a measuring run's step, what is on air kept, shader folders
    /// reloaded, the snapshot published; until the `Switcher` is dropped.
    pub(super) fn run(&mut self) {
        while !self.shared.quit.load(Ordering::Relaxed) {
            self.watchdog.round();
            let asked = self.carry_out_commands();
            self.follow_windows();
            self.measure_step();
            self.lock_timelines();
            if self.timelines.settle(self.clock.clock().seconds()) {
                self.publish_timelines();
            }
            self.play_music();
            self.run_automix();
            self.wait_for_colors();
            self.keep_on_air();
            if self.positions_kept.elapsed() >= KEEP_POSITIONS {
                self.keep_positions();
            }
            // shader folders reload like a save in the editor
            for id in self.shaders.changed(&self.catalog, &**self.sources.loader()) {
                self.route_saved(&id);
            }
            if asked || self.published.elapsed() >= PUBLISH {
                self.publish();
            }
        }
        self.close();
    }

    /// Waits for commands until the next snapshot is due and carries them out; whether there were any.
    fn carry_out_commands(&mut self) -> bool {
        let first = self.inbox.wait(PUBLISH.saturating_sub(self.published.elapsed()));
        let commands: Vec<Inbound> = first.into_iter().chain(self.inbox.commands()).collect();
        let asked = !commands.is_empty();
        let measuring = self.shared.measure.lock().is_some();
        for command in commands {
            match command {
                // a measuring run alone switches
                Inbound::Command(Command::Me(..)) if measuring => {}
                Inbound::Command(command) => self.command(command),
                Inbound::Internal(command) => self.internal_command(command),
            }
        }
        asked
    }

    /// What is on air is kept, also when it changed without a command (automix, a script).
    fn keep_on_air(&self) {
        for me in self.running_mes() {
            if let Some(on) = me.view().on_air() {
                self.state.keep_me(&me.name, self.state.shared().on_air(&me.name).with_on_air(on));
            }
        }
    }

    /// Where the timelines and the music are is kept: they stand there when the show starts again.
    fn keep_positions(&mut self) {
        self.positions_kept = Instant::now();
        let now = self.clock.clock().seconds();
        self.state.set_timeline_positions(self.timelines.positions(now));
        self.music.keep_position(now);
        self.publish_music();
    }

    /// The watchdog first; the state written; the multiview's and the MEs' outputs closed; the clock last (an ME that follows it waits
    /// for its ticks).
    pub(super) fn close(&mut self) {
        self.watchdog.stop();
        self.keep_positions();
        self.state.flush();
        self.timelines.flush();
        log::info!("quitting: closing the outputs");
        self.multiview = Err("the show ends".into());
        self.mes.clear();
        log::info!("outputs closed");
        self.clock.stop();
    }

    pub(super) fn command(&mut self, command: Command) {
        if self.operator.mode == ShowMode::Show && command.needs_setup() {
            return self.refuse(command);
        }
        match command {
            Command::Me(me, command) => self.me_command(me, command),
            Command::Scene(id, command) => {
                if !self.changed_kept_colors(&id, &command) {
                    self.controls.command(&id, command);
                }
            }
            Command::Timeline(id, command) => self.timeline_command(id, command),
            Command::Music(command) => self.music_command(command),
            Command::Outputs(command) => self.outputs_command(command),
            Command::Show(command) => self.show_command(command),
        }
    }

    /// Setup mode is off: the command does nothing, and whoever waits for its answer hears why.
    fn refuse(&self, command: Command) {
        let why = NOT_IN_SETUP_MODE.to_string();
        match command {
            Command::Outputs(OutputCommand::Route { id, .. }) => record(&self.answers, |a| a.with_route(id, RouteAnswer { error: Some(why), ..Default::default() })),
            Command::Outputs(OutputCommand::Setup { id, .. }) => record(&self.answers, |a| a.with_setup(id, Err(why))),
            Command::Show(ShowCommand::AddGroup { id, .. }) => record(&self.answers, |a| a.with_group(id, Err(why))),
            // (a test image: asked for again and again)
            _ => {}
        }
    }

    /// A saved scene goes to every ME.
    pub(super) fn route_saved(&self, scene: &SceneId) {
        for me in self.running_mes() {
            me.send(Cmd::Saved { scene: scene.clone(), reload: self.operator.editor_reload });
        }
    }

    /// A measuring run's next move.
    pub(super) fn measure_step(&mut self) {
        let snapshot = self.inbox.handle().snapshot();
        let next = match self.shared.measure.lock().as_mut() {
            Some(measure) => (MeId(measure.me), measure.step(&snapshot)),
            None => return,
        };
        match next {
            (_, Next::Wait) => {}
            (me, Next::Command(command)) => self.me_command(me, command),
            (_, Next::Say(text)) => log::info!("{}", text),
            (_, Next::Done) => *self.shared.ending.lock() = Some(Ending::Measured),
        }
    }
}

/// An answer kept for the next snapshot (`Answers::with_*`).
pub(super) fn record(answers: &Mutex<Answers>, with: impl FnOnce(Answers) -> Answers) {
    let mut kept = answers.lock();
    *kept = with(std::mem::take(&mut *kept));
}
