//! `Presenter`: a thread that sends pictures out, as the switcher reaches it, and what it is told (`OutputsCmd`).

use std::sync::mpsc::Sender;

use laterna_core::show::show_seconds::ShowSeconds;
use laterna_core::api::command::IdentifyRequest;
use laterna_core::show::config::MeName;
use laterna_core::show::route::{Route, Sink};

use super::routing::RoutePhase;

/// A thread that sends pictures out.
#[derive(Clone)]
pub struct Presenter {
    /// the ME whose feeds they are (None: the multiview)
    pub me: Option<MeName>,
    pub commands: Sender<OutputsCmd>,
}

impl Presenter {
    /// For messages.
    pub fn name(&self) -> &str {
        name(self.me.as_ref())
    }
}

/// The ME, or the multiview, in words.
pub(super) fn name(me: Option<&MeName>) -> &str {
    me.map_or("multiview", MeName::as_str)
}

/// What a presenting thread is told about its outputs. It carries it out between two frames.
pub enum OutputsCmd {
    /// a new routing (all routes; the thread takes its own), one step of `apply_routes`; answers when done
    Route(Vec<Route>, RoutePhase, Sender<Result<(), String>>),
    /// `PresentedWindows` changed: its windows are looked up there again; answers once it no longer touches one that is gone,
    /// nor its display
    Windows(Option<Sender<()>>),
    /// these outputs (the thread takes its own) show the test image instead of their pictures; asked again all the time
    Identify(Vec<IdentifyRequest>),
    /// this output (if it is the thread's) is white in the frames at these moments (the show clock's seconds)
    Flash(Sink, Vec<ShowSeconds>),
}
