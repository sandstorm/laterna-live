//! POST /api/outputs: a routing as Setup edits it.

use laterna_core::api::command::{RouteRequest, WindowRequest};
use laterna_core::show::config::DisplayId;
use laterna_core::show::route::{Route, RouteJson};
use laterna_core::FrameRate;
use serde::Deserialize;
use ts_rs::TS;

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
