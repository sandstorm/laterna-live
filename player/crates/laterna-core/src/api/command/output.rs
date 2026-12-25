//! The show's outputs: routing and its answer, the test image, the DeckLink setup's steps.

use laterna_algo_frametime::FrameRate;
use serde::{Deserialize, Serialize};

use crate::api::answer::RequestId;
use crate::api::wizard::WizardAnswer;
use crate::show::routing::me_edit::MeEdit;
use laterna_show_types::ids::MeId;
use crate::show::routing::restart::Restart;
use crate::show::routing::route::Route;
use crate::show::settings::FullScreen;
use crate::show::routing::surface::Surface;

/// The show's outputs: routing, output windows, devices.
#[derive(PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum OutputCommand {
    /// a new routing, applied to the running MEs and saved in show.json (answer: `Answers::route`)
    #[serde(skip)]
    Route { id: RequestId, request: RouteRequest },
    /// these outputs show the test image for the next moment (asked again as long as it is wanted)
    Identify { outputs: Vec<IdentifyRequest> },
    /// the sound's delay measured against the picture: `DELAY_TEST_FLASHES` white frames on this output, above all it shows, a
    /// second apart; each with a click on the PA for the same frame of the show clock. A camera and a microphone where the audience
    /// is say how much earlier the click is heard than the flash is seen
    DelayTest { output: Route },
    /// the outputs that failed are tried again now (answer: `Answers::retry`)
    #[serde(skip)]
    Retry(RequestId),
    /// the ME's first window open and full screen, or no longer full screen (an ME without a window gets one)
    Fullscreen { me: MeId, on: FullScreen },
    /// the ME's first window open or closed (an ME without a window gets one)
    ShowWindow { me: MeId, open: bool },
    /// the display of the ME's first window gets a refresh rate that fits the show
    DisplayRate { me: MeId },
    /// the show runs at the refresh rate of the display of the ME's first window (until it ends)
    ShowRate { me: MeId },
    /// the DeckLink setup started, answered, cancelled or looked at (answer: `Answers::setup`; what it shows:
    /// `OutputsView::setup`)
    #[serde(skip)]
    Setup { id: RequestId, request: WizardRequest },
}

/// What a routing request asks for: all of it, or nothing.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct RouteRequest {
    /// all outputs from now on, on the names the MEs have then
    pub routes: Vec<Route>,
    /// the surfaces from now on (None: as they are); the routes on them follow them (`surface::normalized`)
    pub surfaces: Option<Vec<Surface>>,
    /// the show's frame rate from now on (None: as it is)
    pub frame_rate: Option<FrameRate>,
    /// the show's MEs from now on (None: as they are)
    pub mes: Option<Vec<MeEdit>>,
    /// only trims and sections changed (sent while one is dragged)
    pub adjust: bool,
    /// nothing is changed: only asked what it takes (`RouteAnswer::needs_restart`), or why it is refused
    pub check: bool,
    /// the operator knows that the show, or an ME, starts again if this takes it (`restart::Drastic`); else such a routing is refused
    pub restart: bool,
    /// the routing it was edited from: refused if another one was applied since (None: not checked, as for an adjustment)
    pub revision: Option<RoutingRevision>,
}

/// Which routing is in effect: one more with every routing applied, also a window opened or closed; an adjustment (a trim, a
/// section dragged) keeps it. Two devices that edit the routing then do not overwrite each other's. Counts from 0 in each run.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct RoutingRevision(pub u64);

impl RoutingRevision {
    pub fn next(self) -> RoutingRevision {
        RoutingRevision(self.0 + 1)
    }
}

/// Why a routing edited from an older one is refused.
pub const CHANGED_ELSEWHERE: &str = "the routing changed on another device";

/// How a routing went: applied (and saved), refused, applied in part (the outputs that opened run), or saved for the
/// start that follows now.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct RouteAnswer {
    pub error: Option<String>,
    pub partly: bool,
    pub saved: bool,
    /// the show ends now and starts again with it
    pub restarts: bool,
    /// what would start again for it: the answer to a check, or why it is refused without `restart` (None: it is done while the
    /// show runs)
    pub needs_restart: Option<Restart>,
    /// refused as it was edited from an older routing (`CHANGED_ELSEWHERE`): the page takes the routing again
    pub stale: bool,
    /// the routing in effect with it
    pub revision: RoutingRevision,
}

/// How many flashes a delay test has (`OutputCommand::DelayTest`), a second apart.
pub const DELAY_TEST_FLASHES: u32 = 8;

/// An output that shows the test image: its route, the words for it (name, connection), flashing or not.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct IdentifyRequest {
    pub route: Route,
    pub lines: [String; 2],
    #[serde(default)]
    pub flash: bool,
    /// a grid over the ME's whole picture instead, of which the output shows its section: for lining up displays
    #[serde(default)]
    pub grid: bool,
}

/// A step of the DeckLink setup. As JSON: `{"do": "start", "simulate": false}`, `{"do": "answer", "n": 3, "answer":
/// {"pick": 1}}`, `{"do": "cancel"}`, `{"do": "look"}`.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum WizardRequest {
    /// a controller shows it (the setup ends when none has for a while)
    Look,
    /// with a made-up card (`simulate`) or the real ones
    Start {
        #[serde(default)]
        simulate: bool,
    },
    /// the answer to question `n`
    Answer { n: u64, answer: WizardAnswer },
    Cancel,
}
