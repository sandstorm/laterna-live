//! Setup's requests: a routing (POST /api/outputs), the test image (POST /api/identify), the MEs (POST /api/mes),
//! a step of the DeckLink setup (POST /api/setup).

use laterna_core::api::command::{IdentifyRequest, MeEdit, RouteRequest, WizardRequest, WindowRequest};
use laterna_core::api::wizard::WizardAnswer;
use laterna_core::show::route::{Route, RouteJson};
use laterna_core::FrameRate;
use laterna_core::show::config::DisplayId;
use serde::Deserialize;
use ts_rs::TS;

/// POST /api/outputs: the failed outputs tried again, or a routing.
#[derive(Deserialize, TS)]
#[serde(untagged)]
pub enum OutputsRequest {
    Retry { retry: bool },
    Routing(RoutingRequest),
}

/// A routing (with each output window's "open" and "display"), the show's frame rate from now on; `trim`: only trims
/// changed (sent while a slider moves).
#[derive(Deserialize, TS)]
pub struct RoutingRequest {
    pub routes: Vec<SetupRoute>,
    #[serde(rename = "frameRate")]
    #[ts(optional, as = "Option<f64>")]
    pub frame_rate: Option<FrameRate>,
    #[ts(optional)]
    pub trim: Option<bool>,
}

/// A route as Setup sends it: a `Route`'s JSON, for an output window with its display.
#[derive(Deserialize, TS)]
pub struct SetupRoute {
    #[serde(flatten)]
    #[ts(flatten)]
    pub route: RouteJson,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub display: Option<DisplayId>,
}

/// POST /api/identify: these outputs show the test image for the next moment.
#[derive(Deserialize, TS)]
pub struct IdentifyRequestJson {
    pub outputs: Vec<IdentifyOutput>,
}

/// An output, the words it shows (its name, its connection), flashing or not.
#[derive(Deserialize, TS)]
pub struct IdentifyOutput {
    pub output: Route,
    pub lines: [String; 2],
    #[serde(default)]
    pub flash: bool,
}

/// POST /api/mes: the show's MEs from now on.
#[derive(Deserialize, TS)]
pub struct MesRequest {
    pub mes: Vec<MeEdit>,
}

/// POST /api/setup: the DeckLink setup started (`simulate`: with a made-up card), cancelled, or question `n` answered.
#[derive(Deserialize, TS)]
#[serde(untagged)]
pub enum WizardRequestJson {
    Start {
        start: bool,
        #[ts(optional)]
        simulate: Option<bool>,
    },
    Cancel {
        cancel: bool,
    },
    Answer {
        n: u64,
        answer: WizardAnswer,
    },
}

impl RoutingRequest {
    /// The routing as the switcher takes it; the window routes' "open" and display are what is asked of the windows.
    pub fn request(self) -> Result<RouteRequest, String> {
        let routes = self.routes.iter().map(|asked| Route::try_from(asked.route.clone())).collect::<Result<Vec<_>, _>>()?;
        let windows = (self.routes.iter().enumerate())
            .filter(|(_, asked)| asked.route.window.is_some())
            .map(|(route, asked)| WindowRequest { route, open: asked.route.open, display: asked.display })
            .collect();
        Ok(RouteRequest { routes, windows, frame_rate: self.frame_rate, trim: self.trim.unwrap_or(false) })
    }
}

impl IdentifyRequestJson {
    /// The outputs that show the test image, their lines cut to 60 characters.
    pub fn requests(self) -> Result<Vec<IdentifyRequest>, String> {
        let line = |text: &str| text.chars().take(60).collect::<String>();
        let ask = |output: IdentifyOutput| Ok(IdentifyRequest { route: output.output, lines: output.lines.each_ref().map(|text| line(text)), flash: output.flash });
        self.outputs.into_iter().map(ask).collect()
    }
}

impl From<WizardRequestJson> for WizardRequest {
    fn from(request: WizardRequestJson) -> WizardRequest {
        match request {
            WizardRequestJson::Start { start: true, simulate } => WizardRequest::Start { simulate: simulate.unwrap_or(false) },
            WizardRequestJson::Cancel { cancel: true } => WizardRequest::Cancel,
            WizardRequestJson::Answer { n, answer } => WizardRequest::Answer(n, answer),
            _ => WizardRequest::Look,
        }
    }
}
