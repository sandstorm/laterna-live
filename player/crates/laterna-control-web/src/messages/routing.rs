//! POST /api/outputs: a routing as the Routing screen edits it.

use laterna_core::api::command::{RouteRequest, RoutingRevision};
use laterna_core::show::routing::me_edit::MeEdit;
use laterna_core::show::routing::route::Route;
use laterna_core::show::routing::surface::Surface;
use laterna_core::FrameRate;
use serde::Deserialize;
use ts_rs::TS;

/// A routing (every output of the show and the surfaces they are on), the show's frame rate and MEs from now on (none: as they are); `adjust`: only trims and sections changed (sent while a
/// slider moves); `restart`: the show, or an ME, may start again for it (without: a change that needs that is refused);
/// `check`: nothing is changed, only asked what it takes (`RoutingReply::needsRestart`).
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RoutingRequest {
    pub routes: Vec<Route>,
    #[ts(optional)]
    pub surfaces: Option<Vec<Surface>>,
    #[ts(optional, as = "Option<f64>")]
    pub frame_rate: Option<FrameRate>,
    #[ts(optional)]
    pub mes: Option<Vec<MeEdit>>,
    #[ts(optional)]
    pub adjust: Option<bool>,
    #[ts(optional)]
    pub check: Option<bool>,
    #[ts(optional)]
    pub restart: Option<bool>,
    /// `Outputs::revision` of the routing it was edited from (none: not checked)
    #[ts(optional)]
    pub revision: Option<u64>,
}

impl RoutingRequest {
    pub fn request(self) -> RouteRequest {
        RouteRequest { routes: self.routes, surfaces: self.surfaces, frame_rate: self.frame_rate, mes: self.mes, adjust: self.adjust.unwrap_or(false), check: self.check.unwrap_or(false), restart: self.restart.unwrap_or(false), revision: self.revision.map(RoutingRevision) }
    }
}
