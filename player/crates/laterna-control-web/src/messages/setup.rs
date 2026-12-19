//! Setup's requests: a routing (POST /api/outputs), the test image (POST /api/identify), the MEs (POST /api/mes),
//! a step of the DeckLink setup (POST /api/setup).

use laterna_core::api::command::{IdentifyAsk, MeEdit, RouteRequest, SetupRequest, WindowAsk};
use laterna_core::api::wizard::WizardAnswer;
use laterna_core::show::route::Route;
use laterna_core::Rate;
use serde::Deserialize;
use serde_json::{Map, Value};
use ts_rs::TS;

/// POST /api/outputs: the failed outputs tried again, or a routing.
#[derive(Deserialize, TS)]
#[serde(untagged)]
pub enum OutputsRequest {
    Retry { retry: bool },
    Routing(RoutingRequest),
}

/// A routing (with each output window's "on" and "display"), the show's frame rate from now on; `trim`: only trims
/// changed (sent while a slider moves).
#[derive(Deserialize, TS)]
pub struct RoutingRequest {
    pub routes: Vec<RouteAsked>,
    #[ts(optional)]
    pub fps: Option<f64>,
    #[ts(optional)]
    pub trim: Option<bool>,
}

/// A route as Setup sends it: a `Route`'s JSON (read by `Route::parse`), for an output window with its display.
#[derive(Deserialize, TS)]
#[ts(as = "RouteAskedJson")]
pub struct RouteAsked {
    #[serde(flatten)]
    pub route: Map<String, Value>,
    pub display: Option<usize>,
}

/// `RouteAsked`'s JSON, for TypeScript.
#[derive(TS)]
#[allow(dead_code)]
struct RouteAskedJson {
    #[ts(flatten)]
    route: laterna_core::show::route::RouteJson,
    #[ts(optional = nullable)]
    display: Option<usize>,
}

/// POST /api/identify: these outputs show the test image for the next moment.
#[derive(Deserialize, TS)]
pub struct IdentifyRequest {
    pub outputs: Vec<IdentifyOutput>,
}

/// An output, the words it shows (its name, its connection), flashing or not.
#[derive(Deserialize, TS)]
pub struct IdentifyOutput {
    #[ts(as = "Route")]
    pub output: Value,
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
pub enum WizardRequest {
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
    /// The routing as the switcher takes it; the window routes' "on" and display are what is asked of the windows.
    pub fn request(self) -> Result<RouteRequest, String> {
        let routes = self.routes.iter().map(|asked| Route::parse(&Value::Object(asked.route.clone()), None)).collect::<Result<Vec<_>, _>>()?;
        let windows = (self.routes.iter().enumerate())
            .filter(|(_, asked)| asked.route.contains_key("window"))
            .map(|(route, asked)| WindowAsk { route, open: asked.route.get("on").and_then(|on| on.as_bool()), display: asked.display })
            .collect();
        let fps = self.fps.map(|fps| Rate::from_fps(fps).ok_or("the show's frame rate is a number above 0")).transpose()?;
        Ok(RouteRequest { routes, windows, fps, trim: self.trim.unwrap_or(false) })
    }
}

impl IdentifyRequest {
    /// The outputs that show the test image, their lines cut to 60 characters.
    pub fn asks(self) -> Result<Vec<IdentifyAsk>, String> {
        let line = |text: &str| text.chars().take(60).collect::<String>();
        let ask = |output: IdentifyOutput| Ok(IdentifyAsk { route: Route::parse(&output.output, None)?, lines: output.lines.each_ref().map(|text| line(text)), flash: output.flash });
        self.outputs.into_iter().map(ask).collect()
    }
}

impl From<WizardRequest> for SetupRequest {
    fn from(request: WizardRequest) -> SetupRequest {
        match request {
            WizardRequest::Start { start: true, simulate } => SetupRequest::Start { simulate: simulate.unwrap_or(false) },
            WizardRequest::Cancel { cancel: true } => SetupRequest::Cancel,
            WizardRequest::Answer { n, answer } => SetupRequest::Answer(n, answer),
            _ => SetupRequest::Look,
        }
    }
}
