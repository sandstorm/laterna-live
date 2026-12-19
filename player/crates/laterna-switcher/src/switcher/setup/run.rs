//! The wizard's run: the show's DeckLink outputs closed, the wizard asked through the page, then its result applied or
//! the routing from before back.

use std::panic::{catch_unwind, AssertUnwindSafe};

use laterna_core::show::route::{describe, Feed, Route, Sink};
use serde_json::{json, Value};

use crate::me;
use crate::switcher::routing::{put_routes, Routing};
use super::wizard::Wizard;

fn is_card(r: &Route) -> bool {
    matches!(r.sink, Sink::DeckLink(_))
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
