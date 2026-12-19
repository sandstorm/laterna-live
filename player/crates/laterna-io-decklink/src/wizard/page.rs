//! `page`: the wizard asked through a callback, and its result as JSON. A card switched on the way is switched back
//! when the wizard does not finish.

use std::path::Path;

use serde_json::{json, Value};

use super::card::Card;
use super::model::short_name;
use super::outcome::Outcome;
use super::pictogram::Pic;
use super::questions::Ui;
use super::steps::wizard;

/// The wizard, asking through `ask`. Its last question is {"result": {"mode", "goal", "checked", "found", "cables" (pictograms),
/// "lines", "outputs": [{"decklink": spec, "names": [what a spec may call the device]}], "switched"}}; its answer
/// (which ME and feed) comes back merged into the result. Not finished: a switched card is switched back. `memory`: the
/// file the connectors identified are remembered in, per card and configuration (`recall`).
pub fn page(simulate: bool, memory: Option<&Path>, ask: &mut dyn FnMut(Value) -> Result<Value, String>) -> Result<Value, String> {
    if simulate {
        let dir = std::env::temp_dir().to_string_lossy().into_owned();
        page_with(&mut Card::Sim { profile: "4dhd".into(), empty: false }, Some(&dir), memory, ask)
    } else {
        page_with(&mut Card::Driver, None, memory, ask)
    }
}

/// `page` on a given card; `out_dir`: where a simulated card's test pattern goes.
pub(super) fn page_with(
    card: &mut Card, out_dir: Option<&str>, memory: Option<&Path>, ask: &mut dyn FnMut(Value) -> Result<Value, String>,
) -> Result<Value, String> {
    let before = card.profile();
    let finished = wizard(out_dir, card, Ui { request: &mut *ask, notes: vec![], memory }).and_then(|outcome| {
        let switched = card.profile() != before;
        let mut result = result_json(&outcome, switched);
        let answer = ask(json!({"result": result.clone()}))?;
        for k in ["me", "feed"] {
            result[k] = answer[k].clone();
        }
        Ok(result)
    });
    finished.map_err(|e| match (&before, card.profile()) {
        (Some(before), Some(now)) if *before != now => {
            let switched_back = card.devices().first().map(|device| card.set_profile(device, before));
            match switched_back {
                Some(Ok(())) => format!("{}; the card is switched back to \"{}\"", e, before),
                _ => format!("{}; the card stays switched to \"{}\"", e, now),
            }
        }
        _ => e,
    })
}

fn result_json(outcome: &Outcome, switched: bool) -> Value {
    let map = &outcome.map;
    let pic = |below: Vec<String>| Pic { labels: map.labels.clone(), duo2: map.duo2, below, current: None }.to_json();
    let outputs: Vec<Value> = outcome
        .outs
        .iter()
        .map(|out| {
            let device = &out.device;
            let names = [device.index.to_string(), short_name(device), device.name.clone()];
            json!({"decklink": format!("{}:{}:{}", device.index, outcome.mode, out.kind), "names": names})
        })
        .collect();
    let lines: Vec<String> = outcome.lines.iter().map(|line| line.split_whitespace().collect::<Vec<_>>().join(" ")).collect();
    json!({
        "mode": outcome.mode, "goal": outcome.goal.name(), "checked": map.tested,
        "found": pic(outcome.found()), "cables": pic(outcome.below.clone()), "lines": lines,
        "outputs": outputs, "switched": switched,
    })
}

#[cfg(test)]
mod tests;
