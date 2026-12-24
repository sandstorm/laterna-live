//! `Setup`: the wizard's state between the surfaces and its thread (the question asked, the answer), and the
//! requests that start, answer or cancel it.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_core::api::command::WizardRequest;
use laterna_core::api::wizard::{WizardView, WizardAnswer, WizardEnd, WizardQuestion, WizardStep};
use parking_lot::{Condvar, Mutex, MutexGuard};
use serde_json::Value;

use crate::switcher::routing::Routing;
use super::run::run;

/// Runs the wizard (with a simulated card): asks question by question, each a `WizardQuestion` as JSON answered by a
/// `WizardAnswer` as JSON; Err when it does not finish.
pub type Wizard = fn(simulate: bool, ask: &mut dyn FnMut(Value) -> Result<Value, String>) -> Result<Value, String>;

/// No controller showed the question for so long: the wizard ends.
const AWAY: Duration = Duration::from_secs(180);

#[derive(Default)]
pub(super) struct State {
    pub(super) running: bool,
    /// the show's DeckLink outputs are closed for it
    pub(super) off_air: bool,
    /// counts the questions: an answer names the one it is for (a double tap must not answer the next)
    pub(super) question_number: u64,
    pub(super) question: Option<WizardQuestion>,
    pub(super) answer: Option<WizardAnswer>,
    pub(super) cancelled: bool,
    /// when a controller last showed it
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

    /// What the controllers show.
    pub fn view(&self) -> WizardView {
        let state = self.lock();
        WizardView {
            running: state.running,
            off_air: state.off_air,
            step: state.question.clone().map(|question| WizardStep { n: state.question_number, question }),
            ended: state.ended.clone(),
        }
    }

    /// A controller shows it.
    pub fn look(&self) {
        self.lock().seen = Some(Instant::now());
    }

    /// The answer to question `question_number`; one to an older question is left out. Waits a moment for the next
    /// question, so that the snapshot that says it was answered shows the next one.
    pub fn answer(&self, question_number: u64, answer: WizardAnswer) {
        let mut state = self.lock();
        if state.question.is_some() && state.question_number == question_number {
            state.question = None;
            state.answer = Some(answer);
            self.changed.notify_all();
            self.changed.wait_while_for(&mut state, |state| state.running && state.question.is_none(), Duration::from_millis(400));
        }
    }

    pub fn cancel(&self) {
        let mut state = self.lock();
        if state.running {
            state.cancelled = true;
            self.changed.notify_all();
        }
    }

    pub(super) fn ask(&self, question: WizardQuestion) -> Result<WizardAnswer, String> {
        let mut state = self.lock();
        state.question_number += 1;
        state.question = Some(question);
        state.answer = None;
        self.changed.notify_all();
        let end = loop {
            if state.cancelled {
                break Err("cancelled".to_string());
            }
            if let Some(answer) = state.answer.take() {
                break Ok(answer);
            }
            if state.seen.is_none_or(|t| t.elapsed() > AWAY) {
                break Err(format!("ended: no page has shown it for {} minutes", AWAY.as_secs() / 60));
            }
            self.changed.wait_for(&mut state, Duration::from_secs(1));
        };
        state.question = None;
        end
    }
}

/// Starts the wizard in a thread of its own. `simulate`: a made-up card; nothing of the show changes.
pub fn start(routing: &Arc<Routing>, simulate: bool) -> Result<(), String> {
    let wizard = routing.wizard.ok_or("built without DeckLink")?;
    {
        let mut state = routing.setup.lock();
        if state.running {
            return Err("the DeckLink setup runs already".into());
        }
        *state = State { running: true, question_number: state.question_number, seen: Some(Instant::now()), ..Default::default() };
    }
    let thread_routing = routing.clone();
    let spawned = std::thread::Builder::new().name("decklink setup".into()).spawn(move || {
        let end = catch_unwind(AssertUnwindSafe(|| run(&thread_routing, wizard, simulate))).unwrap_or_else(|_| Err("stopped by an error in the program".into()));
        let (ok, text) = match end {
            Ok(text) => (true, text),
            Err(e) => (false, e),
        };
        log::info!("DeckLink setup: {}", text);
        let mut state = thread_routing.setup.lock();
        *state = State { question_number: state.question_number, ended: Some(WizardEnd { ok, text }), ..Default::default() };
    });
    if let Err(e) = spawned {
        *routing.setup.lock() = State::default();
        return Err(e.to_string());
    }
    Ok(())
}

/// A `WizardRequest` carried out (an answer waits a moment for the next question). Each says a controller shows it.
pub fn request(routing: &Arc<Routing>, req: WizardRequest) -> Result<(), String> {
    match req {
        WizardRequest::Look => {}
        WizardRequest::Start { simulate } => start(routing, simulate)?,
        WizardRequest::Answer { n: question_number, answer } => routing.setup.answer(question_number, answer),
        WizardRequest::Cancel => routing.setup.cancel(),
    }
    routing.setup.look();
    Ok(())
}
