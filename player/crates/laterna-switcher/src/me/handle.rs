//! Starting an ME's thread, and what the switcher holds of it: `MeHandle` (its view, its frames) and its commands (`Cmd`).

use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};

use arc_swap::ArcSwap;
use laterna_base_gl::{self as gl, ShareGroup};
use laterna_core::api::command::{IdentifyRequest, MeCommand};
use laterna_core::api::me_view::MeView;
use laterna_core::ports::OutputFactory;
use laterna_core::show::automix::Automix;
use laterna_core::show::config::{MeName, MeSpec, OutputWindow};
use laterna_core::show::settings::{EditorReload, TransitionRate};

use crate::clock::{ClockRole, FrameRate};
use crate::show::MeParts;
use super::frames::Frames;
use super::me::Me;
use super::outputs::{OutSurface, RoutePhase};

/// How an ME runs, besides its `MeSpec`.
pub struct MeSettings {
    pub transition_rate: TransitionRate,
    /// starts running itself (None: automix off)
    pub automix: Option<Automix>,
    pub frame_rate: FrameRate,
    /// swaps of the output window wait for the display (and pace the ME)
    pub vsync: bool,
    pub show: MeParts,
    pub clock: Arc<crate::clock::Clock>,
    /// this ME advances the show clock, or waits for its ticks
    pub clock_role: ClockRole,
    /// this ME's number: its reader number for shared sources
    pub reader: usize,
}

/// What the switcher tells an ME.
pub enum Cmd {
    Me(MeCommand),
    /// an AUTO together with another ME's, at that one's rate
    Auto(TransitionRate),
    /// a scene was saved in the editor: reloaded on preview, on program too with `EditorReload::AlsoProgram`
    Saved { scene: String, reload: EditorReload },
    /// a value edited in the editor (a source param, e.g. "port/<op>/<port>") for the copies of `scene` here;
    /// those on air (PGM, a key on) only with `EditorReload::AlsoProgram`
    Edit { scene: String, param: String, value: laterna_source::ParamValue, reload: EditorReload },
    /// the output window shown (presented by the ME from now on) or hidden (None)
    Window(Option<Arc<OutSurface>>),
    /// the output window let go; answers once the ME no longer touches it nor its display
    ReleaseWindow(Sender<()>),
    /// another frame rate (an output with a clock keeps its own)
    FrameRate(FrameRate),
    /// a new routing (all MEs' routes; the ME takes its own), one step of apply_routes; answers when done
    Route(Vec<laterna_core::show::route::Route>, RoutePhase, Sender<Result<(), String>>),
    /// these outputs (the ME takes its own) show the test image instead of their feeds; asked again all the time
    Identify(Vec<IdentifyRequest>),
    Quit,
}

/// The switcher's side of an ME's thread; dropping it ends the thread.
pub struct MeHandle {
    pub name: MeName,
    pub frames: Arc<Frames>,
    /// what the ME does, swapped whole once a frame (`view`)
    pub(crate) views: Arc<ArcSwap<MeView>>,
    pub window: Option<OutputWindow>,
    commands: Sender<Cmd>,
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
    /// For another thread (one that applies routings).
    pub fn sender(&self) -> Sender<Cmd> {
        self.commands.clone()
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
    let (ready, wait_ready) = channel::<Result<Arc<Frames>, String>>();
    let views = Arc::new(ArcSwap::from_pointee(MeView::default()));
    let (name, window) = (spec.name.clone(), spec.window);
    let thread_views = views.clone();
    let thread = std::thread::Builder::new()
        .name(format!("ME {}", spec.name))
        .spawn(move || {
            let mut me = match make_me(spec, group, settings, make_outputs, thread_views) {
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
    Ok(MeHandle { name, frames, views, window, commands, thread: Some(thread) })
}

/// The ME, made in a GL turn; with serialized GL its context is current only during a turn.
fn make_me(spec: MeSpec, group: ShareGroup, settings: MeSettings, make_outputs: Arc<dyn OutputFactory>, views: Arc<ArcSwap<MeView>>) -> Result<Me, String> {
    let guard = gl::serial();
    let me = Me::new(spec, group, settings, make_outputs, views)?;
    if guard.is_some() {
        me.gl.release_current();
    }
    Ok(me)
}
