//! The setup's tests: a result goes on air; cancel and errors bring the outputs back.

use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_core::show::route::{describe, Route};
use parking_lot::Mutex;
use serde_json::{json, Value};

use crate::me::{Cmd, RoutePhase};
use crate::switcher::routing::Routing;
use crate::switcher::routing::tests::routing_with;
use super::wizard::{start, Wizard};

/// An ME "A" that writes down each routing it gets, and a show with two DeckLink outputs and a Syphon one.
fn show(wizard: Wizard) -> (Arc<Routing>, Arc<Mutex<Vec<String>>>) {
    let (tx, rx) = std::sync::mpsc::channel();
    let got: Arc<Mutex<Vec<String>>> = Default::default();
    let g = got.clone();
    std::thread::spawn(move || {
        while let Ok(c) = rx.recv() {
            if let Cmd::Route(routes, phase, ack) = c {
                if matches!(phase, RoutePhase::Open) {
                    g.lock().push(routes.iter().map(describe).collect::<Vec<_>>().join(", "));
                }
                let _ = ack.send(Ok(()));
            }
        }
    });
    let mut s = routing_with("A", tx);
    s.wizard = Some(wizard);
    *s.routes.lock() = [json!({"decklink": "0:1080p50:fill"}), json!({"decklink": "Duo (4):1080p50:fill"}), json!({"syphon": "x"})]
        .iter()
        .map(|v| Route::parse(v, Some("A")).unwrap())
        .collect();
    (Arc::new(s), got)
}

fn until(shared: &Routing, what: &str, f: impl Fn(&Value) -> bool) -> Value {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        let p = shared.setup.page();
        if f(&p) {
            return p;
        }
        assert!(Instant::now() < end, "{}: {}", what, p);
        std::thread::sleep(Duration::from_millis(5));
    }
}

const BEFORE: &str = "DeckLink 0:1080p50:fill, DeckLink Duo (4):1080p50:fill, Syphon \"x\"";

fn asks(_: bool, ask: &mut dyn FnMut(Value) -> Result<Value, String>) -> Result<Value, String> {
    let result = json!({"outputs": [{"decklink": "0:1080p25:fillkey", "names": ["0", "Duo (1)"]}], "switched": false});
    let a = ask(json!({"result": result}))?;
    let mut v = result;
    v["me"] = a["me"].clone();
    v["feed"] = a["feed"].clone();
    Ok(v)
}

#[test]
fn the_result_goes_on_air() {
    let (shared, got) = show(asks);
    start(&shared, false).unwrap();
    assert!(start(&shared, false).is_err(), "one at a time");
    let p = until(&shared, "question", |p| !p["question"].is_null());
    assert!(shared.setup.off_air());
    assert_eq!(got.lock().last().unwrap(), "Syphon \"x\"", "the cards are free");
    assert_eq!(p["question"]["result"]["replaces"], json!(["DeckLink 0:1080p50:fill (A program)"]));
    let n = p["n"].as_u64().unwrap();
    shared.setup.answer(n + 1, json!({}));
    assert!(shared.setup.running() && !shared.setup.page()["question"].is_null(), "an answer to another question");
    shared.setup.answer(n, json!({"me": "A", "feed": "keys"}));
    let p = until(&shared, "end", |p| p["running"] == false);
    assert_eq!(p["ended"]["ok"], true, "{}", p);
    assert_eq!(got.lock().last().unwrap(), "DeckLink Duo (4):1080p50:fill, Syphon \"x\", DeckLink 0:1080p25:fillkey");
    assert_eq!(shared.routes.lock().len(), 3);
    assert!(!shared.setup.off_air());
}

#[test]
fn cancel_and_errors_bring_the_outputs_back() {
    let (shared, got) = show(asks);
    start(&shared, false).unwrap();
    until(&shared, "question", |p| !p["question"].is_null());
    shared.setup.cancel();
    let p = until(&shared, "cancel", |p| p["running"] == false);
    assert_eq!(p["ended"]["ok"], false);
    assert_eq!(got.lock().last().unwrap(), BEFORE);
    // an ME that is not there
    start(&shared, false).unwrap();
    let p = until(&shared, "question", |p| !p["question"].is_null());
    shared.setup.answer(p["n"].as_u64().unwrap(), json!({"me": "NOPE", "feed": "keys"}));
    until(&shared, "refused", |p| p["running"] == false);
    assert_eq!(got.lock().last().unwrap(), BEFORE);
    let (shared, got) = show(|_, _| panic!("in the wizard"));
    start(&shared, false).unwrap();
    until(&shared, "panic", |p| p["running"] == false);
    assert_eq!(got.lock().last().unwrap(), BEFORE);
    // simulated: the show is left alone
    let (shared, got) = show(|_, _| Ok(json!({})));
    start(&shared, true).unwrap();
    until(&shared, "simulated", |p| p["running"] == false);
    assert!(got.lock().is_empty());
}
