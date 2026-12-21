//! The wizard's run: the show's DeckLink outputs closed, the wizard asked through the surfaces, then its result
//! applied or the routing from before back.

use std::panic::{catch_unwind, AssertUnwindSafe};

use laterna_core::api::wizard::{WizardAnswer, WizardQuestion, WizardResult};
use laterna_core::show::config::MeName;
use laterna_core::show::route::{describe, Feed, Route, Shown, Sink};
use serde_json::Value;

use crate::outputs;
use crate::switcher::routing::{put_routes, Routing};
use super::wizard::Wizard;

fn is_card(r: &Route) -> bool {
    matches!(r.sink, Sink::DeckLink(_))
}

/// What the wizard chose: its result, and the ME and feed its outputs show.
struct Chosen {
    result: WizardResult,
    me: MeName,
    feed: String,
}

pub(super) fn run(routing: &Routing, wizard: Wizard, simulate: bool) -> Result<String, String> {
    let old = routing.routes.lock().clone();
    let closes = !simulate && old.iter().any(is_card);
    if closes {
        cards_off_air(routing, &old);
    }
    let mut chosen = None;
    // (the wizard speaks JSON: its questions and answers as laterna-core's types)
    let mut ask = |question: Value| ask(routing, &old, simulate, question, &mut chosen);
    let finished = catch_unwind(AssertUnwindSafe(|| wizard(simulate, &mut ask))).unwrap_or_else(|_| Err("stopped by an error in the program".into()));
    if simulate {
        return finished.map(|_| "simulated card: nothing was changed".into());
    }
    let applied = finished.and_then(|_| chosen.ok_or("the setup ended without a result".to_string())).and_then(|chosen| apply(routing, &old, &chosen));
    applied.map_err(|e| if closes { restore(routing, &old, e) } else { e })
}

/// The card is the wizard's while it runs: the show's routing without its DeckLink outputs.
fn cards_off_air(routing: &Routing, old: &[Route]) {
    routing.setup.lock().off_air = true;
    log::info!("DeckLink setup: the DeckLink outputs are off air until it ends");
    let others: Vec<Route> = old.iter().filter(|r| !is_card(r)).cloned().collect();
    // an output that does not open has nothing to do with the cards
    let _ = outputs::apply_routes(&routing.presenters, &others);
}

/// One question to the surfaces and its answer. What it asks at the end also says which outputs of the show go; the
/// answer to that is `chosen`.
fn ask(routing: &Routing, old: &[Route], simulate: bool, question: Value, chosen: &mut Option<Chosen>) -> Result<Value, String> {
    let mut question: WizardQuestion = serde_json::from_value(question).map_err(|e| format!("a question the setup does not know: {}", e))?;
    if let WizardQuestion::Result { result } = &mut question {
        result.replaces = old.iter().filter(|o| !stays(o, result)).map(|o| format!("{} ({})", describe(o), shown(&o.shows))).collect();
        result.simulated = simulate;
    }
    let answer = routing.setup.ask(question.clone())?;
    if let (WizardQuestion::Result { result }, WizardAnswer::OnAir { me, feed }) = (question, &answer) {
        *chosen = Some(Chosen { result, me: me.clone(), feed: feed.clone() });
    }
    serde_json::to_value(answer).map_err(|e| e.to_string())
}

/// The wizard's outputs on air and saved; what the setup ends with.
fn apply(routing: &Routing, old: &[Route], chosen: &Chosen) -> Result<String, String> {
    let answer = put_routes(routing, new_routes(old, chosen)?);
    let error = answer.error.clone().unwrap_or_default();
    match (answer.error.is_none(), answer.partly) {
        (true, _) => Ok(if answer.saved { "outputs on air, saved".to_string() } else { "outputs on air".to_string() }),
        (_, true) => Ok(format!("applied in part: {}", error)),
        _ => Err(error),
    }
}

/// The routing from before back, after `error`.
fn restore(routing: &Routing, old: &[Route], error: String) -> String {
    match outputs::apply_routes(&routing.presenters, old) {
        Ok(()) => format!("{}; the outputs from before are back", error),
        Err(again) => format!("{}; the outputs from before: {}", error, again),
    }
}

/// What an output shows, in words.
fn shown(shows: &Shown) -> String {
    match shows {
        Shown::Me { me, feed, .. } => format!("{} {}", me, feed.name()),
        Shown::Multiview => "multiview".into(),
    }
}

/// An output of the show the wizard's result leaves alone: no DeckLink, or another device of a card that was not
/// switched (switched: its devices are others now).
fn stays(r: &Route, result: &WizardResult) -> bool {
    let Sink::DeckLink(spec) = &r.sink else { return true };
    let device = spec.split(':').next().unwrap_or("").trim();
    let used = result.outputs.iter().flat_map(|o| &o.names).any(|n| n.eq_ignore_ascii_case(device));
    !result.switched && !used
}

/// The show's routing with the wizard's outputs, which show the chosen feed of the chosen ME. An output on a device the
/// show used already keeps its name.
fn new_routes(old: &[Route], chosen: &Chosen) -> Result<Vec<Route>, String> {
    let feed = Feed::parse(&chosen.feed)?;
    let mut routes: Vec<Route> = old.iter().filter(|r| stays(r, &chosen.result)).cloned().collect();
    for output in &chosen.result.outputs {
        let sink = Sink::DeckLink(output.decklink.clone());
        let on_device = |r: &&Route| !chosen.result.switched && r.decklink_device() == output.decklink.split(':').next();
        let name = old.iter().find(on_device).and_then(|r| r.name.clone());
        routes.push(Route { sink, name, shows: Shown::Me { me: chosen.me.clone(), feed, ftb: true }, trim: 1.0, section: None, surface: None, open: true });
    }
    Ok(routes)
}
