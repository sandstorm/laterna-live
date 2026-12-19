//! `Setup`: the wizard's state between the surfaces and its thread (the question asked, the answer), and the
//! requests that start, answer or cancel it.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_core::api::command::SetupRequest;
use laterna_core::api::wizard::{SetupView, WizardAnswer, WizardEnd, WizardQuestion, WizardStep};
use parking_lot::{Condvar, Mutex, MutexGuard};
use serde_json::Value;

use crate::switcher::routing::Routing;
use super::run::run;

/// Runs the wizard (with a simulated card): asks question by question, each a `WizardQuestion` as JSON answered by a
/// `WizardAnswer` as JSON; Err when it does not finish.
pub type Wizard = fn(simulate: bool, ask: &mut dyn FnMut(Value) -> Result<Value, String>) -> Result<Value, String>;

/// No surface showed the question for so long: the wizard ends.
const AWAY: Duration = Duration::from_secs(180);

#[derive(Default)]
pub(super) struct State {
    pub(super) running: bool,
    /// the show's DeckLink outputs are closed for it
    pub(super) off_air: bool,
    /// counts the questions: an answer names the one it is for (a double tap must not answer the next)
    pub(super) n: u64,
    pub(super) question: Option<WizardQuestion>,
    pub(super) answer: Option<WizardAnswer>,
    pub(super) cancelled: bool,
    /// when a surface last showed it
    pub(super) seen: Option<Instant>,
    pub(super) ended: Option<WizardEnd>,
}

#[derive(Default)]
pub struct Setup {
    state: Mutex<State>,
    changed: Condvar,
}

impl Setup {
    pub(super) fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock()
    }

    pub fn running(&self) -> bool {
        self.lock().running
    }

    pub fn off_air(&self) -> bool {
        self.lock().off_air
    }

    /// What the surfaces show.
    pub fn view(&self) -> SetupView {
        let s = self.lock();
        SetupView {
            running: s.running,
            off_air: s.off_air,
            step: s.question.clone().map(|question| WizardStep { n: s.n, question }),
            ended: s.ended.clone(),
        }
    }

    /// A surface shows it.
    pub fn look(&self) {
        self.lock().seen = Some(Instant::now());
    }

    /// The answer to question `n`; one to an older question is left out. Waits a moment for the next question, so
    /// that the snapshot that says it was answered shows the next one.
    pub fn answer(&self, n: u64, answer: WizardAnswer) {
        let mut s = self.lock();
        if s.question.is_some() && s.n == n {
            s.question = None;
            s.answer = Some(answer);
            self.changed.notify_all();
            self.changed.wait_while_for(&mut s, |s| s.running && s.question.is_none(), Duration::from_millis(400));
        }
    }

    pub fn cancel(&self) {
        let mut s = self.lock();
        if s.running {
            s.cancelled = true;
            self.changed.notify_all();
        }
    }

    pub(super) fn ask(&self, question: WizardQuestion) -> Result<WizardAnswer, String> {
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
            self.changed.wait_for(&mut s, Duration::from_secs(1));
        };
        s.question = None;
        end
    }
}

/// Starts the wizard in a thread of its own. `simulate`: a made-up card; nothing of the show changes.
pub fn start(shared: &Arc<Routing>, simulate: bool) -> Result<(), String> {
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
        log::info!("DeckLink setup: {}", text);
        let mut s = sh.setup.lock();
        *s = State { n: s.n, ended: Some(WizardEnd { ok, text }), ..Default::default() };
    });
    if let Err(e) = spawned {
        *shared.setup.lock() = State::default();
        return Err(e.to_string());
    }
    Ok(())
}

/// A `SetupRequest` carried out (an answer waits a moment for the next question). Each says a surface shows it.
pub fn request(o: &Arc<Routing>, req: SetupRequest) -> Result<(), String> {
    match req {
        SetupRequest::Look => {}
        SetupRequest::Start { simulate } => start(o, simulate)?,
        SetupRequest::Answer(n, a) => o.setup.answer(n, a),
        SetupRequest::Cancel => o.setup.cancel(),
    }
    o.setup.look();
    Ok(())
}
