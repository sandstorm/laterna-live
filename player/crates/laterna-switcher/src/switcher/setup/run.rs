//! The wizard's run: the show's DeckLink outputs closed, the wizard asked through the surfaces, then its result
//! applied or the routing from before back.

use std::panic::{catch_unwind, AssertUnwindSafe};

use laterna_core::api::wizard::{WizardAnswer, WizardQuestion, WizardResult};
use laterna_core::show::route::{describe, Feed, Route, Sink};
use serde_json::Value;

use crate::me;
use crate::switcher::routing::{put_routes, Routing};
use super::wizard::Wizard;

fn is_card(r: &Route) -> bool {
    matches!(r.sink, Sink::DeckLink(_))
}

/// What the wizard chose: its result, and the ME and feed its outputs show.
struct Chosen {
    result: WizardResult,
    me: String,
    feed: String,
}

pub(super) fn run(shared: &Routing, wizard: Wizard, simulate: bool) -> Result<String, String> {
    let mes = &shared.mes;
    let old = shared.routes.lock().clone();
    let closes = !simulate && old.iter().any(is_card);
    if closes {
        shared.setup.lock().off_air = true;
        log::info!("DeckLink setup: the DeckLink outputs are off air until it ends");
        let others: Vec<Route> = old.iter().filter(|r| !is_card(r)).cloned().collect();
        // an output that does not open has nothing to do with the cards
        let _ = me::apply_routes(mes, &others);
    }
    let mut chosen = None;
    // (the wizard speaks JSON: its questions and answers as laterna-core's types)
    let mut ask = |q: Value| -> Result<Value, String> {
        let mut q: WizardQuestion = serde_json::from_value(q).map_err(|e| format!("a question the setup does not know: {}", e))?;
        // what it asks at the end also says which outputs of the show go
        if let WizardQuestion::Result { result } = &mut q {
            result.replaces = old.iter().filter(|o| !stays(o, result)).map(|o| format!("{} ({} {})", describe(o), o.me, o.feed.name())).collect();
            result.simulated = simulate;
        }
        let a = shared.setup.ask(q.clone())?;
        if let (WizardQuestion::Result { result }, WizardAnswer::OnAir { me, feed }) = (q, &a) {
            chosen = Some(Chosen { result, me: me.clone(), feed: feed.clone() });
        }
        serde_json::to_value(a).map_err(|e| e.to_string())
    };
    let finished = catch_unwind(AssertUnwindSafe(|| wizard(simulate, &mut ask))).unwrap_or_else(|_| Err("stopped by an error in the program".into()));
    if simulate {
        return finished.map(|_| "simulated card: nothing was changed".into());
    }
    let applied = finished.and_then(|_| chosen.ok_or("the setup ended without a result".to_string())).and_then(|c| new_routes(&old, &c)).and_then(|routes| {
        let r = put_routes(shared, &routes, &Default::default());
        let error = r.error.clone().unwrap_or_default();
        match (r.error.is_none(), r.partly) {
            (true, _) => Ok(if r.saved { "outputs on air, saved".to_string() } else { "outputs on air".to_string() }),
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
fn stays(r: &Route, result: &WizardResult) -> bool {
    let Sink::DeckLink(spec) = &r.sink else { return true };
    let device = spec.split(':').next().unwrap_or("").trim();
    let used = result.outputs.iter().flat_map(|o| &o.names).any(|n| n.eq_ignore_ascii_case(device));
    !result.switched && !used
}

/// The show's routing with the wizard's outputs, which show the chosen feed of the chosen ME.
fn new_routes(old: &[Route], c: &Chosen) -> Result<Vec<Route>, String> {
    let feed = Feed::parse(&c.feed)?;
    let mut routes: Vec<Route> = old.iter().filter(|r| stays(r, &c.result)).cloned().collect();
    for o in &c.result.outputs {
        routes.push(Route { sink: Sink::DeckLink(o.decklink.clone()), me: c.me.clone(), feed, ftb: true, trim: 1.0, on: true });
    }
    Ok(routes)
}
