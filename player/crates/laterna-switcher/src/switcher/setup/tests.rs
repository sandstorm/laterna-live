//! The setup's tests: a result goes on air; cancel and errors bring the outputs back.

use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_core::api::wizard::{CardPicture, WizardAnswer, WizardOutput, WizardQuestion, WizardResult, WizardView};
use laterna_core::show::routing::route::{describe, Route};
use parking_lot::Mutex;
use serde_json::json;

use crate::outputs::{OutputsCmd, RoutePhase};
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
            if let OutputsCmd::Route(routes, phase, ack) = c {
                if matches!(phase, RoutePhase::Open) {
                    g.lock().push(routes.iter().map(describe).collect::<Vec<_>>().join(", "));
                }
                let _ = ack.send(Ok(()));
            }
        }
    });
    let mut s = routing_with("A", tx);
    s.wizard = Some(wizard);
    *s.routes.lock() = [json!({"decklink": "0:1080p50:fill", "me": "A"}), json!({"decklink": "Duo (4):1080p50:fill", "me": "A"}), json!({"syphon": "x", "me": "A"})]
        .into_iter()
        .map(|v| serde_json::from_value::<Route>(v).unwrap())
        .collect();
    (Arc::new(s), got)
}

fn until(shared: &Routing, what: &str, f: impl Fn(&WizardView) -> bool) -> WizardView {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        shared.setup.look();
        let v = shared.setup.view();
        if f(&v) {
            return v;
        }
        assert!(Instant::now() < end, "{}: {:?}", what, v);
        std::thread::sleep(Duration::from_millis(5));
    }
}

const BEFORE: &str = "DeckLink 0:1080p50:fill, DeckLink Duo (4):1080p50:fill, Syphon \"x\"";

/// A wizard that asks only for the ME and feed of its result (as io-decklink's does at its end).
fn asks(_: bool, ask: &mut dyn FnMut(WizardQuestion) -> Result<WizardAnswer, String>) -> Result<(), String> {
    let pic = CardPicture { labels: vec!["1".into()], below: vec!["".into()], clock: false, current: None };
    let outputs = vec![WizardOutput { decklink: "0:1080p25:fillkey".into(), names: vec!["0".into(), "Duo (1)".into()] }];
    let result = WizardResult { mode: "1080p25".into(), goal: "synced".into(), checked: true, found: pic.clone(), cables: pic, lines: vec![], outputs, switched: false, replaces: vec![], simulated: false };
    ask(WizardQuestion::Result { result }).map(|_| ())
}

fn on_air(me: &str) -> WizardAnswer {
    WizardAnswer::OnAir { me: me.into(), feed: "dsks".into() }
}

#[test]
fn the_result_goes_on_air() {
    let (shared, got) = show(asks);
    start(&shared, false).unwrap();
    assert!(start(&shared, false).is_err(), "one at a time");
    let v = until(&shared, "question", |v| v.step.is_some());
    assert!(v.off_air);
    assert_eq!(got.lock().last().unwrap(), "Syphon \"x\"", "the cards are free");
    let step = v.step.unwrap();
    let WizardQuestion::Result { result } = &step.question else { panic!("{:?}", step) };
    assert_eq!(result.replaces, ["DeckLink 0:1080p50:fill (A program)"]);
    shared.setup.answer(step.n + 1, on_air("A"));
    assert!(shared.setup.running() && shared.setup.view().step.is_some(), "an answer to another question");
    shared.setup.answer(step.n, on_air("A"));
    let v = until(&shared, "end", |v| !v.running);
    assert!(v.ended.as_ref().unwrap().ok, "{:?}", v);
    assert_eq!(got.lock().last().unwrap(), "DeckLink Duo (4):1080p50:fill, Syphon \"x\", DeckLink 0:1080p25:fillkey");
    assert_eq!(shared.routes.lock().len(), 3);
    assert!(!shared.setup.off_air());
}

#[test]
fn cancel_and_errors_bring_the_outputs_back() {
    let (shared, got) = show(asks);
    start(&shared, false).unwrap();
    until(&shared, "question", |v| v.step.is_some());
    shared.setup.cancel();
    let v = until(&shared, "cancel", |v| !v.running);
    assert!(!v.ended.unwrap().ok);
    assert_eq!(got.lock().last().unwrap(), BEFORE);
    // an ME that is not there
    start(&shared, false).unwrap();
    let v = until(&shared, "question", |v| v.step.is_some());
    shared.setup.answer(v.step.unwrap().n, on_air("NOPE"));
    until(&shared, "refused", |v| !v.running);
    assert_eq!(got.lock().last().unwrap(), BEFORE);
    let (shared, got) = show(|_, _| panic!("in the wizard"));
    start(&shared, false).unwrap();
    until(&shared, "panic", |v| !v.running);
    assert_eq!(got.lock().last().unwrap(), BEFORE);
    // one that ends without a result
    let (shared, got) = show(|_, _| Ok(()));
    start(&shared, false).unwrap();
    let v = until(&shared, "no result", |v| !v.running);
    assert!(v.ended.unwrap().text.contains("without a result"));
    assert_eq!(got.lock().last().unwrap(), BEFORE);
    // simulated: the show is left alone
    let (shared, got) = show(|_, _| Ok(()));
    start(&shared, true).unwrap();
    until(&shared, "simulated", |v| !v.running);
    assert!(got.lock().is_empty());
}
