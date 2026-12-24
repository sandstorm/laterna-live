//! Starting an ME's thread, and what the switcher holds of it: `MeHandle` (its view, its frames) and its commands (`Cmd`).

use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};

use arc_swap::ArcSwap;
use laterna_base_gl::{self as gl, ShareGroup};
use laterna_show_types::ids::{ControlName, MeName, SceneId};
use laterna_core::api::command::MeCommand;
use laterna_core::api::me_view::MeView;
use laterna_core::ports::OutputFactory;
use laterna_core::show::catalog::Catalog;
use laterna_core::show::costs::Costs;
use laterna_core::show::published::Reader;
use laterna_core::show::state::{OnAir, PerFrame};
use laterna_show_timeline::PlayingTimelines;
use laterna_core::show::automix::Automix;
use laterna_core::show::config::MeSpec;
use laterna_core::show::settings::{EditorReload, TransitionRate};

use crate::clock::{ClockRole, FrameRate};
use crate::outputs::{OutputPorts, Outputs, OutputsCmd, Presenter, PresentedWindows};
use crate::frames::Frames;
use crate::playing::beat::Beat;
use crate::source::registry::SourceRegistry;
use super::me::Me;

/// What an ME reads of the show, and where it reports what a scene costs.
#[derive(Clone)]
pub struct MeReads {
    pub catalog: Arc<Catalog>,
    pub per_frame: Reader<PerFrame>,
    /// what was on it when it last ran (None: nothing known)
    pub left: Option<OnAir>,
    /// the running sources, shared between the MEs
    pub sources: Arc<SourceRegistry>,
    pub costs: Arc<Costs>,
    pub beat: Arc<Beat>,
    pub timelines: Reader<PlayingTimelines>,
}

/// How an ME runs, besides its `MeSpec`.
pub struct MeSettings {
    pub transition_rate: TransitionRate,
    /// starts running itself (None: automix off)
    pub automix: Option<Automix>,
    pub frame_rate: FrameRate,
    /// swaps of one of its windows wait for the display (and pace the ME)
    pub vsync: bool,
    pub show: MeReads,
    pub clock: Arc<crate::clock::Clock>,
    /// this ME advances the show clock, or waits for its ticks
    pub clock_role: ClockRole,
    /// this ME's number: its reader number for shared sources
    pub reader: usize,
    /// the show's windows that are open
    pub presented_windows: Arc<PresentedWindows>,
}

/// What the switcher tells an ME.
pub enum Cmd {
    Me(MeCommand),
    /// an AUTO together with another ME's, at that one's rate
    Auto(TransitionRate),
    /// a scene was saved in the editor: reloaded on preview, on program too with `EditorReload::AlsoProgram`
    Saved { scene: SceneId, reload: EditorReload },
    /// a value edited in the editor (a source param, e.g. "port/<op>/<port>") for the copies of `scene` here;
    /// those on air (PGM, a key on) only with `EditorReload::AlsoProgram`
    Edit { scene: SceneId, param: ControlName, value: laterna_source::ParamValue, reload: EditorReload },
    /// another frame rate (an output with a clock keeps its own)
    FrameRate(FrameRate),
    Quit,
}

/// The switcher's side of an ME's thread; dropping it ends the thread.
pub struct MeHandle {
    pub name: MeName,
    pub frames: Arc<Frames>,
    /// what the ME does, swapped whole once a frame (`view`)
    pub(crate) views: Arc<ArcSwap<MeView>>,
    commands: Sender<Cmd>,
    outputs: Sender<OutputsCmd>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl MeHandle {
    /// What the ME does, as of its last frame.
    pub fn view(&self) -> Arc<MeView> {
        self.views.load_full()
    }

    pub fn send(&self, command: Cmd) {
        let _ = self.commands.send(command);
    }
    /// Its outputs, for another thread (one that applies routings).
    pub fn presenter(&self) -> Presenter {
        Presenter { me: Some(self.name.clone()), commands: self.outputs.clone() }
    }
}

impl Drop for MeHandle {
    fn drop(&mut self) {
        let _ = self.commands.send(Cmd::Quit);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Starts the ME thread; returns once its context, outputs and frame textures exist (or failed).
pub fn start(spec: MeSpec, group: ShareGroup, settings: MeSettings, make_outputs: Arc<dyn OutputFactory>) -> Result<MeHandle, String> {
    let (commands, received) = channel();
    let (outputs, outputs_asked) = channel();
    let (ready, wait_ready) = channel::<Result<Arc<Frames>, String>>();
    let views = Arc::new(ArcSwap::from_pointee(MeView::default()));
    let name = spec.name.clone();
    let thread_views = views.clone();
    let thread = std::thread::Builder::new()
        .name(format!("ME {}", spec.name))
        .spawn(move || {
            // the outputs first: a DeckLink mode decides the frame size
            let ports = OutputPorts { make: make_outputs, presented_windows: settings.presented_windows.clone() };
            let outputs = Outputs::open(Some(spec.name.clone()), &spec.routes, ports, outputs_asked);
            let mut me = match make_me(spec, group, settings, outputs, thread_views) {
                Ok(me) => me,
                Err(e) => {
                    let _ = ready.send(Err(e));
                    return;
                }
            };
            let _ = ready.send(Ok(me.multiview.frames().clone()));
            me.run(received);
        })
        .map_err(|e| e.to_string())?;
    let frames = wait_ready.recv().map_err(|_| format!("ME {}: thread ended", name))??;
    Ok(MeHandle { name, frames, views, commands, outputs, thread: Some(thread) })
}

/// The ME, made in a GL turn; with serialized GL its context is current only during a turn.
fn make_me(spec: MeSpec, group: ShareGroup, settings: MeSettings, outputs: Outputs, views: Arc<ArcSwap<MeView>>) -> Result<Me, String> {
    let guard = gl::serial();
    let me = Me::new(spec, group, settings, outputs, views)?;
    if guard.is_some() {
        me.gl.release_current();
    }
    Ok(me)
}
