//! The DeckLink wizard (laterna_io_decklink::wizard) on the Outputs page. While it runs the card is its own: every DeckLink
//! output of the show is closed. At the end its outputs are applied, or the routing from before comes back: on cancel,
//! on an error, and when no page has shown the wizard for a while (a closed tab must not keep the outputs off).

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::me;
use super::route::{describe, Feed, Route, Sink};
use super::outputs::{put_routes, Outputs};
use laterna_core::command::SetupRequest;

/// Runs the wizard (with a simulated card): asks the page question by question; what the page chose at the end.
pub type Wizard = fn(simulate: bool, ask: &mut dyn FnMut(Value) -> Result<Value, String>) -> Result<Value, String>;

/// No page asked for the question for so long: the wizard ends.
const AWAY: Duration = Duration::from_secs(180);

#[derive(Default)]
struct State {
    running: bool,
    /// the show's DeckLink outputs are closed for it
    off_air: bool,
    /// counts the questions: an answer names the one it is for (a double tap must not answer the next)
    n: u64,
    question: Option<Value>,
    answer: Option<Value>,
    cancelled: bool,
    /// when a page last showed it
    seen: Option<Instant>,
    /// how the last run ended: (applied, text)
    ended: Option<(bool, String)>,
}

#[derive(Default)]
pub struct Setup {
    state: Mutex<State>,
    changed: Condvar,
}

impl Setup {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn running(&self) -> bool {
        self.lock().running
    }

    pub fn off_air(&self) -> bool {
        self.lock().off_air
    }

    /// GET /api/setup: what a page shows; it counts as one that is there.
    pub fn page(&self) -> Value {
        let mut s = self.lock();
        s.seen = Some(Instant::now());
        json!({
            "running": s.running, "n": s.n, "question": s.question,
            "ended": s.ended.as_ref().map(|(ok, text)| json!({"ok": ok, "text": text})),
        })
    }

    /// The page's answer to question `n`; one to an older question is left out. Waits a moment for the next question, so
    /// that the page has it at once.
    pub fn answer(&self, n: u64, answer: Value) {
        let mut s = self.lock();
        if s.question.is_some() && s.n == n {
            s.question = None;
            s.answer = Some(answer);
            self.changed.notify_all();
            drop(self.changed.wait_timeout_while(s, Duration::from_millis(400), |s| s.running && s.question.is_none()));
        }
    }

    pub fn cancel(&self) {
        let mut s = self.lock();
        if s.running {
            s.cancelled = true;
            self.changed.notify_all();
        }
    }

    fn ask(&self, question: Value) -> Result<Value, String> {
        let mut s = self.lock();
        s.n += 1;
        s.question = Some(question);
        s.answer = None;
        self.changed.notify_all();
        let end = loop {
            if s.cancelled {
                break Err("cancelled".to_string());
            }
            if let Some(a) = s.answer.take() {
                break Ok(a);
            }
            if s.seen.is_none_or(|t| t.elapsed() > AWAY) {
                break Err(format!("ended: no page has shown it for {} minutes", AWAY.as_secs() / 60));
            }
            s = self.changed.wait_timeout(s, Duration::from_secs(1)).unwrap_or_else(|e| e.into_inner()).0;
        };
        s.question = None;
        end
    }
}

/// Starts the wizard in a thread of its own. `simulate`: a made-up card; nothing of the show changes.
pub fn start(shared: &Arc<Outputs>, simulate: bool) -> Result<(), String> {
    let wizard = shared.wizard.ok_or("built without DeckLink")?;
    {
        let mut s = shared.setup.lock();
        if s.running {
            return Err("the DeckLink setup runs already".into());
        }
        *s = State { running: true, n: s.n, seen: Some(Instant::now()), ..Default::default() };
    }
    let sh = shared.clone();
    let spawned = std::thread::Builder::new().name("decklink setup".into()).spawn(move || {
        let end = catch_unwind(AssertUnwindSafe(|| run(&sh, wizard, simulate))).unwrap_or_else(|_| Err("stopped by an error in the program".into()));
        let (ok, text) = match end {
            Ok(t) => (true, t),
            Err(e) => (false, e),
        };
        me::say(&sh.log, format!("DeckLink setup: {}", text));
        let mut s = sh.setup.lock();
        *s = State { n: s.n, ended: Some((ok, text)), ..Default::default() };
    });
    if let Err(e) = spawned {
        *shared.setup.lock() = State::default();
        return Err(e.to_string());
    }
    Ok(())
}

/// What the Outputs page asks of the wizard; the answer is what it shows now (or {"error"}).
pub fn request(o: &Arc<Outputs>, req: SetupRequest) -> Value {
    match req {
        SetupRequest::Look => {}
        SetupRequest::Start { simulate } => {
            if let Err(e) = start(o, simulate) {
                return json!({"error": e});
            }
        }
        SetupRequest::Answer(n, a) => o.setup.answer(n, a),
        SetupRequest::Cancel => o.setup.cancel(),
    }
    o.setup.page()
}

fn is_card(r: &Route) -> bool {
    matches!(r.sink, Sink::DeckLink(_))
}

fn run(shared: &Outputs, wizard: Wizard, simulate: bool) -> Result<String, String> {
    let mes = &shared.mes;
    let old = shared.routes.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let closes = !simulate && old.iter().any(is_card);
    if closes {
        shared.setup.lock().off_air = true;
        me::say(&shared.log, "DeckLink setup: the DeckLink outputs are off air until it ends".into());
        let others: Vec<Route> = old.iter().filter(|r| !is_card(r)).cloned().collect();
        // an output that does not open has nothing to do with the cards
        let _ = me::apply_routes(mes, &others);
    }
    // what it asks at the end also says which outputs of the show go
    let mut ask = |mut q: Value| {
        if let Some(r) = q.get_mut("result") {
            let gone: Vec<String> = old.iter().filter(|o| !stays(o, r)).map(|o| format!("{} ({} {})", describe(o), o.me, o.feed.name())).collect();
            r["replaces"] = json!(gone);
            r["simulated"] = json!(simulate);
        }
        shared.setup.ask(q)
    };
    let chosen = catch_unwind(AssertUnwindSafe(|| wizard(simulate, &mut ask))).unwrap_or_else(|_| Err("stopped by an error in the program".into()));
    if simulate {
        return chosen.map(|_| "simulated card: nothing was changed".into());
    }
    let applied = chosen.and_then(|v| new_routes(&old, &v)).and_then(|routes| {
        let r = put_routes(shared, &routes, &Default::default());
        let error = r.error.clone().unwrap_or_default();
        match (r.error.is_none(), r.partly) {
            (true, _) => Ok(if r.saved { "outputs on air, saved in show.json".to_string() } else { "outputs on air".to_string() }),
            (_, true) => Ok(format!("applied in part: {}", error)),
            _ => Err(error),
        }
    });
    applied.map_err(|e| {
        if !closes {
            return e;
        }
        match me::apply_routes(mes, &old) {
            Ok(()) => format!("{}; the outputs from before are back", e),
            Err(again) => format!("{}; the outputs from before: {}", e, again),
        }
    })
}

/// An output of the show the wizard's result leaves alone: no DeckLink, or another device of a card that was not
/// switched (switched: its devices are others now).
fn stays(r: &Route, result: &Value) -> bool {
    let Sink::DeckLink(spec) = &r.sink else { return true };
    let device = spec.split(':').next().unwrap_or("").trim();
    let used = result["outputs"].as_array().into_iter().flatten().flat_map(|o| o["names"].as_array().into_iter().flatten()).filter_map(|n| n.as_str()).any(|n| n.eq_ignore_ascii_case(device));
    result["switched"] != true && !used
}

/// The show's routing with the wizard's outputs, which show `feed` of `me`.
fn new_routes(old: &[Route], result: &Value) -> Result<Vec<Route>, String> {
    let me = result["me"].as_str().ok_or("which ME?")?;
    let feed = Feed::parse(result["feed"].as_str().unwrap_or(""))?;
    let mut routes: Vec<Route> = old.iter().filter(|r| stays(r, result)).cloned().collect();
    for o in result["outputs"].as_array().into_iter().flatten() {
        let spec = o["decklink"].as_str().ok_or("an output without a device")?;
        routes.push(Route { sink: Sink::DeckLink(spec.into()), me: me.into(), feed, ftb: true, trim: 1.0, on: true });
    }
    Ok(routes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live::me::{Cmd, RoutePhase};
    use crate::live::outputs::tests::outputs_with;

    /// An ME "A" that writes down each routing it gets, and a show with two DeckLink outputs and a Syphon one.
    fn show(wizard: Wizard) -> (Arc<Outputs>, Arc<Mutex<Vec<String>>>) {
        let (tx, rx) = std::sync::mpsc::channel();
        let got: Arc<Mutex<Vec<String>>> = Default::default();
        let g = got.clone();
        std::thread::spawn(move || {
            while let Ok(c) = rx.recv() {
                if let Cmd::Route(routes, phase, ack) = c {
                    if matches!(phase, RoutePhase::Open) {
                        g.lock().unwrap().push(routes.iter().map(describe).collect::<Vec<_>>().join(", "));
                    }
                    let _ = ack.send(Ok(()));
                }
            }
        });
        let mut s = outputs_with("A", tx);
        s.wizard = Some(wizard);
        *s.routes.lock().unwrap() = [json!({"decklink": "0:1080p50:fill"}), json!({"decklink": "Duo (4):1080p50:fill"}), json!({"syphon": "x"})]
            .iter()
            .map(|v| Route::parse(v, Some("A")).unwrap())
            .collect();
        (Arc::new(s), got)
    }

    fn until(shared: &Outputs, what: &str, f: impl Fn(&Value) -> bool) -> Value {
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

    /// The page's side for a test of outputs.html: LATERNA_SETUP_PIPE=1 cargo test page_pipe -- --ignored --nocapture; a request
    /// per line in (as POST /api/setup), the answer per line out.
    #[cfg(feature = "decklink")]
    #[test]
    #[ignore]
    fn page_pipe() {
        let (shared, got) = show(crate::decklink_wizard);
        for line in std::io::stdin().lines().map_while(Result::ok) {
            let v: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
            println!("\n@{}", request(&shared, laterna_control_web::parse::setup_request(&v)));
        }
        println!("\n#{:?}", got.lock().unwrap());
    }

    #[test]
    fn the_result_goes_on_air() {
        let (shared, got) = show(asks);
        start(&shared, false).unwrap();
        assert!(start(&shared, false).is_err(), "one at a time");
        let p = until(&shared, "question", |p| !p["question"].is_null());
        assert!(shared.setup.off_air());
        assert_eq!(got.lock().unwrap().last().unwrap(), "Syphon \"x\"", "the cards are free");
        assert_eq!(p["question"]["result"]["replaces"], json!(["DeckLink 0:1080p50:fill (A program)"]));
        let n = p["n"].as_u64().unwrap();
        shared.setup.answer(n + 1, json!({}));
        assert!(shared.setup.running() && !shared.setup.page()["question"].is_null(), "an answer to another question");
        shared.setup.answer(n, json!({"me": "A", "feed": "keys"}));
        let p = until(&shared, "end", |p| p["running"] == false);
        assert_eq!(p["ended"]["ok"], true, "{}", p);
        assert_eq!(got.lock().unwrap().last().unwrap(), "DeckLink Duo (4):1080p50:fill, Syphon \"x\", DeckLink 0:1080p25:fillkey");
        assert_eq!(shared.routes.lock().unwrap().len(), 3);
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
        assert_eq!(got.lock().unwrap().last().unwrap(), BEFORE);
        // an ME that is not there
        start(&shared, false).unwrap();
        let p = until(&shared, "question", |p| !p["question"].is_null());
        shared.setup.answer(p["n"].as_u64().unwrap(), json!({"me": "NOPE", "feed": "keys"}));
        until(&shared, "refused", |p| p["running"] == false);
        assert_eq!(got.lock().unwrap().last().unwrap(), BEFORE);
        let (shared, got) = show(|_, _| panic!("in the wizard"));
        start(&shared, false).unwrap();
        until(&shared, "panic", |p| p["running"] == false);
        assert_eq!(got.lock().unwrap().last().unwrap(), BEFORE);
        // simulated: the show is left alone
        let (shared, got) = show(|_, _| Ok(json!({})));
        start(&shared, true).unwrap();
        until(&shared, "simulated", |p| p["running"] == false);
        assert!(got.lock().unwrap().is_empty());
    }
}
