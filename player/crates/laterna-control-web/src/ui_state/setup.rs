//! Setup's state: the MEs, the routing, the output windows and displays, the DeckLink devices there are; and the
//! DeckLink setup's question.

use std::collections::BTreeMap;

use laterna_core::api::snapshot::{OutputWindowState, Snapshot};
use laterna_core::api::wizard::{WizardEnd, WizardQuestion};
use laterna_core::show::route::Route;
use laterna_core::show::settings::WindowMode;
use laterna_core::FrameRate;
use laterna_core::show::config::MeName;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::me::{down, DownOutput};

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Outputs {
    pub mes: Vec<SetupMe>,
    /// the routing in effect
    pub routes: Vec<Route>,
    /// per ME: its output window; null: started without windows
    pub windows: Option<BTreeMap<String, OutputWindowState>>,
    /// the displays connected now
    pub displays: Vec<String>,
    /// the show's frame rate
    #[ts(as = "f64")]
    pub frame_rate: FrameRate,
    /// the MEs as show.json has them; null: no show.json
    pub show: Option<ShowMes>,
    /// this run of the process (another when the MEs start again)
    pub run: u64,
    /// the outputs that failed, of every ME
    pub down: Vec<DownOutput>,
    pub devices: Vec<Device>,
    /// the DeckLink setup is there (built with DeckLink)
    pub setup: Option<DeckLinkSetup>,
    /// built with Syphon
    pub syphon: bool,
    /// changes are saved (there is a show.json)
    pub saves: bool,
}

#[derive(Serialize, TS)]
pub struct SetupMe {
    pub name: MeName,
    pub size: (i32, i32),
    /// its DSKs
    pub dsks: usize,
}

/// The MEs as show.json has them (its "frameRate", and per ME "name", "dsks", "frameRate").
#[derive(Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ShowMes {
    #[ts(as = "Option<f64>")]
    pub frame_rate: Option<FrameRate>,
    pub mes: Vec<ShowMe>,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ShowMe {
    pub name: String,
    pub dsks: Option<u32>,
    #[ts(as = "Option<f64>")]
    pub frame_rate: Option<FrameRate>,
}

/// A DeckLink device: its index, its name, the modes it can send.
#[derive(Serialize, TS)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub modes: Vec<String>,
}

#[derive(Serialize, TS)]
pub struct DeckLinkSetup {
    pub running: bool,
}

/// The DeckLink setup as Setup draws it: running, the question and its number (to answer it), how it ended.
#[derive(Serialize, TS)]
pub struct WizardState {
    pub running: bool,
    pub n: u64,
    pub question: Option<WizardQuestion>,
    pub ended: Option<WizardEnd>,
    /// what the last request could not do
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub error: Option<String>,
}

/// Setup's state of the snapshot. `run`: this run of the process (Setup, waiting for the next one, sees it change).
pub fn outputs(snapshot: &Snapshot, devices: Vec<Device>, syphon: bool, saves: bool, run: u64) -> Outputs {
    Outputs {
        mes: snapshot.mes.iter().map(|me| SetupMe { name: me.name.clone(), size: me.size, dsks: me.view.dsks.len() }).collect(),
        routes: snapshot.outputs.routes.clone(),
        windows: (snapshot.window_mode == WindowMode::Windows).then(|| snapshot.mes.iter().filter_map(|me| Some((me.name.0.clone(), me.window?))).collect()),
        displays: snapshot.outputs.displays.clone(),
        frame_rate: snapshot.outputs.frame_rate,
        show: snapshot.outputs.show_mes.clone().and_then(|mes| serde_json::from_value(mes).ok()),
        run,
        down: snapshot.mes.iter().flat_map(|me| down(&me.view)).collect(),
        devices,
        setup: snapshot.outputs.setup.as_ref().map(|setup| DeckLinkSetup { running: setup.running }),
        syphon,
        saves,
    }
}

/// The DeckLink setup of the snapshot (`error`: what the request could not do).
pub fn wizard(snapshot: &Snapshot, error: Option<String>) -> WizardState {
    let setup = snapshot.outputs.setup.clone().unwrap_or_default();
    let n = setup.step.as_ref().map_or(0, |step| step.n);
    WizardState { running: setup.running, n, question: setup.step.map(|step| step.question), ended: setup.ended, error }
}
