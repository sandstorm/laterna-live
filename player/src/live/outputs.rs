//! The Outputs page's commands carried out: a new routing applied to the running MEs and saved in show.json, the
//! output windows it opens or closes, the show's MEs from now on. Applying waits for every ME, so it runs on a thread
//! of its own (`Shell::route`), never on the UI thread.

use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::Mutex;

use laterna_core::command::{RouteAnswer, RouteRequest};
use laterna_core::snapshot::OutputWindow;
use serde_json::{json, Map, Value};

use super::decklink_wizard::{Setup, Wizard};
use super::me::{self, Cmd, Log};
use super::route::{Route, Sink};

/// What applying a routing works with.
pub struct Outputs {
    /// (ME name, its command channel)
    pub mes: Vec<(String, Sender<Cmd>)>,
    /// the routing in effect (as last asked for)
    pub routes: Mutex<Vec<Route>>,
    /// where it is saved (show.json), if anywhere
    pub show_file: Option<PathBuf>,
    /// the DeckLink wizard (None: built without DeckLink) and its run
    pub wizard: Option<Wizard>,
    pub setup: Setup,
    pub log: Log,
}

/// A routing as the switcher carries it out: the routes (output windows on or off as asked), the output windows
/// as they will be, and those whose entry in show.json changes (null: none any more).
#[derive(Debug, PartialEq)]
pub struct Plan {
    pub routes: Vec<Route>,
    /// per ME (None: the page changed only trims, the windows stay)
    pub windows: Option<Vec<OutputWindow>>,
    pub configs: Map<String, Value>,
}

/// Checks a routing against the MEs (`names`), their output windows now and the displays connected.
pub fn plan(req: &RouteRequest, names: &[String], now: &[OutputWindow], displays: usize) -> Result<Plan, String> {
    if req.fps.is_some_and(|f| !(1.0..=240.0).contains(&f)) {
        return Err("the show's frame rate is 1 to 240".into());
    }
    let mut routes = req.routes.clone();
    if req.trim {
        return Ok(Plan { routes, windows: None, configs: Map::new() });
    }
    let mut windows = vec![];
    let mut taken: Vec<(usize, &str)> = vec![];
    for (name, is) in names.iter().zip(now) {
        let Some(k) = routes.iter().position(|r| r.sink == Sink::Window && &r.me == name) else {
            windows.push(OutputWindow::default());
            continue;
        };
        let asked = req.windows.iter().find(|w| w.route == k);
        // (a page that does not say: as it is)
        routes[k].on = asked.and_then(|w| w.open).unwrap_or(is.open);
        let display = asked.and_then(|w| w.display).or(is.display);
        if let Some(d) = display.filter(|_| routes[k].on) {
            if let Some((_, me)) = taken.iter().find(|(t, _)| *t == d) {
                return Err(format!("{} and {} both go to the HDMI display {}", me, name, d));
            }
            if d >= displays && !is.open {
                return Err(format!("{}: the HDMI display {} is not connected", name, d));
            }
            taken.push((d, name));
        }
        windows.push(OutputWindow { open: routes[k].on, has: true, display });
    }
    let configs = names
        .iter()
        .zip(windows.iter().zip(now))
        .filter(|(_, (w, is))| (w.has, w.display) != (is.has, is.display))
        .map(|(name, (w, _))| (name.clone(), if !w.has { Value::Null } else { w.display.map_or(json!(true), |d| json!({"display": d, "fullscreen": true})) }))
        .collect();
    Ok(Plan { routes, windows: Some(windows), configs })
}

/// Applies a routing to the running MEs and saves it. `windows`: the MEs whose output window changes in show.json.
pub fn put_routes(o: &Outputs, routes: &[Route], windows: &Map<String, Value>) -> RouteAnswer {
    let applied = me::apply_routes(&o.mes, routes);
    if let Err(e) = &applied {
        // nothing applied when the routing itself is wrong; else the outputs that opened run
        if super::route::check(routes, &o.mes.iter().map(|b| b.0.clone()).collect::<Vec<_>>()).is_err() {
            return RouteAnswer { error: Some(e.clone()), ..Default::default() };
        }
    }
    *o.routes.lock().unwrap() = routes.to_vec();
    let saved = match &o.show_file {
        Some(f) => laterna_store_folder::show_file::save_routes(f, routes, windows).map(|_| true),
        None => Ok(false),
    };
    match (applied, saved) {
        (Ok(()), Ok(saved)) => RouteAnswer { saved, ..Default::default() },
        (Err(e), _) | (_, Err(e)) => RouteAnswer { error: Some(e), partly: true, saved: false },
    }
}

/// Saves the show's frame rate in show.json (if there is one).
pub fn save_fps(o: &Outputs, fps: f64) -> Result<(), String> {
    o.show_file.as_ref().map_or(Ok(()), |f| laterna_store_folder::show_file::save_fps(f, fps))
}

/// The show's MEs from now on (`mes`: show.json's "mes"): saved; the renamed keep their state. The switcher then
/// starts again.
pub fn save_mes(o: &Outputs, state: &laterna_core::state::State, mes: &Value) -> Result<(), String> {
    if o.setup.running() {
        return Err("the DeckLink setup is running".into());
    }
    let file = o.show_file.as_ref().ok_or("no show.json: start the switcher with --show")?;
    let renamed = laterna_store_folder::show_file::save_mes(file, mes)?;
    state.rename_mes(&renamed);
    Ok(())
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use laterna_core::command::WindowAsk;

    /// The routing of one ME "A" whose command channel is `tx`.
    pub fn outputs_with(me: &str, tx: Sender<Cmd>) -> Outputs {
        Outputs { mes: vec![(me.into(), tx)], routes: Default::default(), show_file: None, wizard: None, setup: Default::default(), log: Default::default() }
    }

    fn window(me: &str) -> Route {
        Route::parse(&json!({"window": true, "me": me}), None).unwrap()
    }

    #[test]
    fn windows_of_a_routing() {
        let names = ["A".to_string(), "B".to_string()];
        let closed = [OutputWindow { open: false, has: true, display: None }, OutputWindow::default()];
        let req = |windows: Vec<WindowAsk>| RouteRequest { routes: vec![window("A"), window("B")], windows, fps: None, trim: false };
        // A opens on display 1, B gets a window it did not have (closed: the page did not say)
        let p = plan(&req(vec![WindowAsk { route: 0, open: Some(true), display: Some(1) }]), &names, &closed, 2).unwrap();
        assert_eq!(p.windows.unwrap(), [OutputWindow { open: true, has: true, display: Some(1) }, OutputWindow { open: false, has: true, display: None }]);
        assert_eq!(p.configs, json!({"A": {"display": 1, "fullscreen": true}, "B": true}).as_object().unwrap().clone());
        let both = vec![WindowAsk { route: 0, open: Some(true), display: Some(0) }, WindowAsk { route: 1, open: Some(true), display: Some(0) }];
        assert!(plan(&req(both), &names, &closed, 2).unwrap_err().contains("both go to the HDMI display 0"));
        assert!(plan(&req(vec![WindowAsk { route: 0, open: Some(true), display: Some(3) }]), &names, &closed, 2).unwrap_err().contains("not connected"));
        // no window route for B any more: its entry goes
        let p = plan(&RouteRequest { routes: vec![], windows: vec![], fps: None, trim: false }, &names, &[OutputWindow::default(), OutputWindow { open: true, has: true, display: None }], 2).unwrap();
        assert_eq!(p.configs.get("B"), Some(&Value::Null));
        assert_eq!(plan(&RouteRequest { routes: vec![], windows: vec![], fps: None, trim: true }, &names, &closed, 2).unwrap().windows, None, "trims only");
        assert!(plan(&RouteRequest { routes: vec![], windows: vec![], fps: Some(0.0), trim: false }, &names, &closed, 2).is_err());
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
        let mut o = outputs_with("A", tx);
        let file = std::env::temp_dir().join(format!("cn-routes-{}.json", std::process::id()));
        std::fs::write(&file, r#"{"fps": 50, "mes": [{"name": "A"}]}"#).unwrap();
        o.show_file = Some(file.clone());
        let syphon = Route::parse(&json!({"syphon": "x", "me": "A"}), None).unwrap();
        assert_eq!(put_routes(&o, std::slice::from_ref(&syphon), &Map::new()), RouteAnswer { saved: true, ..Default::default() });
        assert_eq!(*o.routes.lock().unwrap(), [syphon]);
        let saved = serde_json::from_str::<Value>(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(saved["outputs"][0]["syphon"], "x");
        save_fps(&o, 25.0).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&std::fs::read_to_string(&file).unwrap()).unwrap()["fps"], 25.0);
        // a routing for an ME that does not exist: refused before anything is applied
        let wrong = Route::parse(&json!({"syphon": "x", "me": "NOPE"}), None).unwrap();
        let a = put_routes(&o, &[wrong], &Map::new());
        assert!(!a.partly && a.error.unwrap().contains("NOPE"));
        std::fs::remove_file(&file).unwrap();
    }
}
