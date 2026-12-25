//! `page`: the wizard asked through a callback, and its result. A card switched on the way is switched back
//! when the wizard does not finish.

use std::path::Path;

use laterna_core::api::wizard::{CardPicture, WizardOutput, WizardQuestion, WizardResult};
use laterna_core::show::routing::decklink_spec::{DeckLinkDevice, DeckLinkMode, DeckLinkSpec, Psf};

use super::card::Card;
use super::model::short_name;
use super::outcome::Outcome;
use super::questions::{Ask, Ui};
use super::steps::wizard;

/// The wizard, asking through `ask`. Its last question is the result (`WizardQuestion::Result`), whose answer says which ME
/// and feed the outputs show: whoever asks keeps both. Not finished: a switched card is switched back. `memory`: the
/// file the connectors identified are remembered in, per card and configuration (`recall`).
pub fn page(simulate: bool, memory: Option<&Path>, ask: &mut Ask) -> Result<(), String> {
    if simulate {
        let dir = std::env::temp_dir().to_string_lossy().into_owned();
        page_with(&mut Card::Sim { profile: "4dhd".into(), empty: false }, Some(&dir), memory, ask)
    } else {
        page_with(&mut Card::Driver, None, memory, ask)
    }
}

/// `page` on a given card; `out_dir`: where a simulated card's test pattern goes.
pub(super) fn page_with(card: &mut Card, out_dir: Option<&str>, memory: Option<&Path>, ask: &mut Ask) -> Result<(), String> {
    let before = card.profile();
    let finished = wizard(out_dir, card, Ui { request: &mut *ask, notes: vec![], memory }).and_then(|outcome| {
        let switched = card.profile() != before;
        ask(WizardQuestion::Result { result: result(&outcome, switched) })?;
        Ok(())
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

fn result(outcome: &Outcome, switched: bool) -> WizardResult {
    let map = &outcome.map;
    let pic = |below: Vec<String>| CardPicture { labels: map.labels.clone(), below, clock: map.duo2, current: None };
    let outputs: Vec<WizardOutput> = outcome
        .outs
        .iter()
        .map(|out| {
            let device = &out.device;
            let names = vec![device.index.to_string(), short_name(device), device.name.clone()];
            WizardOutput { decklink: DeckLinkSpec { device: DeckLinkDevice(device.index.to_string()), mode: DeckLinkMode(outcome.mode.clone()), signal: out.signal, psf: Psf(false) }, names }
        })
        .collect();
    let lines: Vec<String> = outcome.lines.iter().map(|line| line.split_whitespace().collect::<Vec<_>>().join(" ")).collect();
    WizardResult {
        mode: outcome.mode.clone(),
        goal: outcome.goal.name().into(),
        checked: map.tested,
        found: pic(outcome.found()),
        cables: pic(outcome.below.clone()),
        lines,
        outputs,
        switched,
        // (the show's: whoever asks fills them in)
        replaces: vec![],
        simulated: false,
    }
}

#[cfg(test)]
mod tests;
