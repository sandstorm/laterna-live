//! The show's outputs: routing and its answer, the test image, the DeckLink setup's steps.

use laterna_algo_frametime::FrameRate;
use serde::{Deserialize, Serialize};

use crate::api::answer::RequestId;
use crate::api::wizard::WizardAnswer;
use crate::show::routing::me_edit::MeEdit;
use laterna_show_types::ids::MeId;
use crate::show::routing::restart::Restart;
use crate::show::routing::route::Route;
use crate::show::settings::{FullScreen, Open};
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
    ShowWindow { me: MeId, open: Open },
    /// the display of the ME's first window gets a refresh rate that fits the show
    DisplayRate { me: MeId },
    /// the show runs at the refresh rate of the display of the ME's first window (until it ends)
    ShowRate { me: MeId },
    /// the DeckLink setup started, answered, cancelled or looked at (answer: `Answers::setup`; what it shows:
    /// `OutputsView::setup`)
    #[serde(skip)]
    Setup { id: RequestId, request: WizardRequest },
}

/// A routing request. As JSON: `{"do": "adjust", "routes": […]}`, `{"do": "apply", "routes": […], "frameRate": 50}`.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum RouteRequest {
    /// only the trims and sections of these routes (sent while one is dragged)
    Adjust { routes: Vec<Route> },
    /// nothing is changed: only asked what it takes (`Live`, `NeedsRestart`), or why it is refused
    Check(NewRouting),
    /// done while the show runs, or refused with `NeedsRestart`
    Apply(NewRouting),
    /// the operator knows that the show, or an ME, starts again if this takes it
    ApplyWithRestart(NewRouting),
}

/// What the outputs show from now on: all of it is applied, or nothing.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct NewRouting {
    /// every output of the show
    pub routes: Vec<Route>,
    /// the surfaces (None: as they are); the routes on them follow them (`surface::normalized`)
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub surfaces: Option<Vec<Surface>>,
    /// the show's frame rate (None: as it is)
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<f64>"))]
    pub frame_rate: Option<FrameRate>,
    /// the show's MEs (None: as they are)
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub mes: Option<Vec<MeEdit>>,
    /// the routing it was edited from: refused if another one was applied since (None: not checked)
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub revision: Option<RoutingRevision>,
}

/// Which routing is in effect: one more with every routing applied, also a window opened or closed; an adjustment (a trim, a
/// section dragged) keeps it. Two devices that edit the routing then do not overwrite each other's. Counts from 0 in each run.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RoutingRevision(pub u64);

impl RoutingRevision {
    pub fn next(self) -> RoutingRevision {
        RoutingRevision(self.0 + 1)
    }
}

/// How a routing request went. As JSON: `{"is": "applied", "saved": true, "revision": 5}`, `{"is": "stale"}`.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum RouteAnswer {
    /// in effect, as `revision`; `saved`: also in show.json
    Applied { saved: bool, revision: RoutingRevision },
    /// in effect as `revision`, but an output does not open, or it is not saved
    Partly { error: String, revision: RoutingRevision },
    /// saved: the show ends now and starts again with it
    Restarting,
    /// nothing is changed
    Refused { error: String },
    /// nothing is changed: another routing was applied since the one it was edited from
    Stale,
    /// nothing is changed: this starts again for it
    NeedsRestart { restart: Restart },
    /// only asked: it is done while the show runs
    Live,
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
