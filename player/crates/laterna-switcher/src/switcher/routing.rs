//! Routing commands carried out: a new routing applied to the running MEs and saved (`ConfigStore`), the output
//! windows it opens or closes, the show's MEs from now on. Applying waits for every ME, so it runs on a thread of
//! its own, never on the switcher's.

use std::sync::Arc;
use std::sync::mpsc::Sender;

use laterna_core::api::command::{MeEdit, RouteAnswer, RouteRequest};
use laterna_core::api::snapshot::OutputWindowState;
use laterna_core::ports::ConfigStore;
use laterna_core::show::config::{DisplayId, MeName, OutputWindow};
use laterna_core::show::route::{Route, Sink};
use parking_lot::Mutex;
use serde_json::{json, Map, Value};

use crate::clock::FrameRate;
use crate::me::{self, Cmd};
use super::setup::{Setup, Wizard};

/// What applying a routing works with.
pub struct Routing {
    /// (ME name, its command channel)
    pub mes: Vec<(MeName, Sender<Cmd>)>,
    /// the routing in effect (as last asked for)
    pub routes: Mutex<Vec<Route>>,
    /// where it is saved, if anywhere
    pub config: Option<Arc<dyn ConfigStore>>,
    /// the DeckLink wizard (None: built without DeckLink) and its run
    pub wizard: Option<Wizard>,
    pub setup: Setup,
}

/// A routing as the switcher carries it out: the routes (output windows on or off as asked), the output windows
/// as they will be, and those whose entry in the saved config changes (null: none any more).
#[derive(Debug, PartialEq)]
pub struct Plan {
    pub routes: Vec<Route>,
    /// per ME (None: the page changed only trims, the windows stay)
    pub windows: Option<Vec<OutputWindowState>>,
    pub configs: Map<String, Value>,
}

/// Checks a routing against the MEs (`names`), their output windows now and the displays connected.
pub fn plan(req: &RouteRequest, names: &[MeName], now: &[OutputWindowState], displays: usize) -> Result<Plan, String> {
    if req.frame_rate.is_some_and(|f| !(1.0..=240.0).contains(&f.fps())) {
        return Err("the show's frame rate is 1 to 240".into());
    }
    let mut routes = req.routes.clone();
    if req.trim {
        return Ok(Plan { routes, windows: None, configs: Map::new() });
    }
    let windows = plan_windows(req, names, now, displays, &mut routes)?;
    let configs = changed_configs(names, &windows, now);
    Ok(Plan { routes, windows: Some(windows), configs })
}

/// Each ME's output window as it will be; its window route is switched on or off to match.
fn plan_windows(req: &RouteRequest, names: &[MeName], now: &[OutputWindowState], displays: usize, routes: &mut [Route]) -> Result<Vec<OutputWindowState>, String> {
    let mut windows = vec![];
    let mut taken: Vec<(DisplayId, &str)> = vec![];
    for (name, is) in names.iter().zip(now) {
        let Some(k) = routes.iter().position(|r| r.sink == Sink::Window && &r.me == name) else {
            windows.push(OutputWindowState::default());
            continue;
        };
        let asked = req.windows.iter().find(|w| w.route == k);
        // (a page that does not say: as it is)
        let open = asked.and_then(|w| w.open).unwrap_or(is.open);
        routes[k] = routes[k].clone().with_open(open);
        let display = asked.and_then(|w| w.display).or(is.display);
        if let Some(display) = display.filter(|_| open) {
            claim_display(&mut taken, display, name, displays, is.open)?;
        }
        windows.push(OutputWindowState { open, has: true, display });
    }
    Ok(windows)
}

/// ME `name`'s window takes `display`: not one another window has, not one that is not connected (unless the window
/// is open there already).
fn claim_display<'a>(taken: &mut Vec<(DisplayId, &'a str)>, display: DisplayId, name: &'a str, displays: usize, open: bool) -> Result<(), String> {
    if let Some((_, other)) = taken.iter().find(|(d, _)| *d == display) {
        return Err(format!("{} and {} both go to the HDMI display {}", other, name, display.0));
    }
    if display.0 >= displays && !open {
        return Err(format!("{}: the HDMI display {} is not connected", name, display.0));
    }
    taken.push((display, name));
    Ok(())
}

/// The saved config's window entry of each ME whose window comes, goes or moves (null: none any more).
fn changed_configs(names: &[MeName], windows: &[OutputWindowState], now: &[OutputWindowState]) -> Map<String, Value> {
    let entry = |w: &OutputWindowState| match w.has {
        false => Value::Null,
        true => serde_json::to_value(OutputWindow { display: w.display, fullscreen: w.display.is_some() }).unwrap_or_default(),
    };
    names
        .iter()
        .zip(windows.iter().zip(now))
        .filter(|(_, (w, is))| (w.has, w.display) != (is.has, is.display))
        .map(|(name, (w, _))| (name.0.clone(), entry(w)))
        .collect()
}

/// Applies a routing to the running MEs and saves it. `windows`: the MEs whose output window changes in the saved config.
pub fn put_routes(routing: &Routing, routes: &[Route], windows: &Map<String, Value>) -> RouteAnswer {
    let applied = me::apply_routes(&routing.mes, routes);
    if let Err(e) = &applied {
        // nothing applied when the routing itself is wrong; else the outputs that opened run
        if laterna_core::show::route::check(routes, &routing.mes.iter().map(|(name, _)| name.clone()).collect::<Vec<_>>()).is_err() {
            return RouteAnswer { error: Some(e.clone()), ..Default::default() };
        }
    }
    *routing.routes.lock() = routes.to_vec();
    let saved = match &routing.config {
        Some(config) => config.save_routes(routes, windows).map(|_| true),
        None => Ok(false),
    };
    match (applied, saved) {
        (Ok(()), Ok(saved)) => RouteAnswer { saved, ..Default::default() },
        (Err(e), _) | (_, Err(e)) => RouteAnswer { error: Some(e), partly: true, saved: false },
    }
}

/// Saves the show's frame rate (if there is a `ConfigStore`).
pub fn save_frame_rate(routing: &Routing, fps: FrameRate) -> Result<(), String> {
    routing.config.as_ref().map_or(Ok(()), |config| config.save_frame_rate(fps))
}

/// The show's MEs from now on: saved (as show.json's "mes"); the renamed (old, new) keep their state.
pub fn save_mes(routing: &Routing, state: &laterna_core::show::state::State, mes: &[MeEdit]) -> Result<Vec<(MeName, MeName)>, String> {
    if routing.setup.running() {
        return Err("the DeckLink setup is running".into());
    }
    let config = routing.config.as_ref().ok_or("the show's config is not saved: changes to the MEs need one")?;
    let renamed = config.save_mes(&json!(mes))?;
    state.rename_mes(&renamed);
    Ok(renamed)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use laterna_core::show::config::ShowConfig;
    use laterna_core::testing::MemoryConfig;
    use laterna_core::api::command::WindowRequest;

    /// The routing of one ME "A" whose command channel is `tx`.
    pub fn routing_with(me: &str, tx: Sender<Cmd>) -> Routing {
        Routing { mes: vec![(me.into(), tx)], routes: Default::default(), config: None, wizard: None, setup: Default::default() }
    }

    fn window(me: &str) -> Route {
        serde_json::from_value::<Route>(json!({"window": true, "me": me})).unwrap()
    }

    #[test]
    fn windows_of_a_routing() {
        let names = [MeName::from("A"), MeName::from("B")];
        let closed = [OutputWindowState { open: false, has: true, display: None }, OutputWindowState::default()];
        let req = |windows: Vec<WindowRequest>| RouteRequest { routes: vec![window("A"), window("B")], windows, frame_rate: None, trim: false };
        // A opens on display 1, B gets a window it did not have (closed: the page did not say)
        let p = plan(&req(vec![WindowRequest { route: 0, open: Some(true), display: Some(DisplayId(1)) }]), &names, &closed, 2).unwrap();
        assert_eq!(p.windows.unwrap(), [OutputWindowState { open: true, has: true, display: Some(DisplayId(1)) }, OutputWindowState { open: false, has: true, display: None }]);
        assert_eq!(p.configs, json!({"A": {"display": 1, "fullscreen": true}, "B": {"fullscreen": false}}).as_object().unwrap().clone());
        let both = vec![WindowRequest { route: 0, open: Some(true), display: Some(DisplayId(0)) }, WindowRequest { route: 1, open: Some(true), display: Some(DisplayId(0)) }];
        assert!(plan(&req(both), &names, &closed, 2).unwrap_err().contains("both go to the HDMI display 0"));
        assert!(plan(&req(vec![WindowRequest { route: 0, open: Some(true), display: Some(DisplayId(3)) }]), &names, &closed, 2).unwrap_err().contains("not connected"));
        // no window route for B any more: its entry goes
        let p = plan(&RouteRequest { routes: vec![], windows: vec![], frame_rate: None, trim: false }, &names, &[OutputWindowState::default(), OutputWindowState { open: true, has: true, display: None }], 2).unwrap();
        assert_eq!(p.configs.get("B"), Some(&Value::Null));
        assert_eq!(plan(&RouteRequest { routes: vec![], windows: vec![], frame_rate: None, trim: true }, &names, &closed, 2).unwrap().windows, None, "trims only");
        assert!(plan(&RouteRequest { routes: vec![], windows: vec![], frame_rate: Some(FrameRate::per_second(500)), trim: false }, &names, &closed, 2).is_err());
    }

    #[test]
    fn routing_is_applied_and_saved() {
        let (tx, rx) = std::sync::mpsc::channel();
        // the ME: takes every routing
        std::thread::spawn(move || {
            for c in rx {
                if let Cmd::Route(_, _, ack) = c {
                    let _ = ack.send(Ok(()));
                }
            }
        });
        let mut o = routing_with("A", tx);
        let config = Arc::new(MemoryConfig::new(ShowConfig { mes: vec![], groups: vec![], frame_rate: Some(FrameRate::per_second(50)), reference: None, always_on_top: None, keep_display_mode: false }));
        o.config = Some(config.clone());
        let syphon = serde_json::from_value::<Route>(json!({"syphon": "x", "me": "A"})).unwrap();
        assert_eq!(put_routes(&o, std::slice::from_ref(&syphon), &Map::new()), RouteAnswer { saved: true, ..Default::default() });
        assert_eq!(*o.routes.lock(), [syphon]);
        assert_eq!(config.saved().routes.unwrap()[0].sink, Sink::Syphon("x".into()));
        save_frame_rate(&o, FrameRate::per_second(25)).unwrap();
        assert_eq!(config.saved().frame_rate, Some(FrameRate::per_second(25)));
        // a routing for an ME that does not exist: refused before anything is applied
        let wrong = serde_json::from_value::<Route>(json!({"syphon": "x", "me": "NOPE"})).unwrap();
        let a = put_routes(&o, &[wrong], &Map::new());
        assert!(!a.partly && a.error.unwrap().contains("NOPE"));
    }
}
