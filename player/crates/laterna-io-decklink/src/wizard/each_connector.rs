//! With the test pattern on air: one question per connector, left to right, "what does its monitor show?", then
//! "is this right?" over all of them. The arrows go back and forth between connectors.

use laterna_core::api::wizard::{CardPicture, WizardItem};

use super::identify::{Map, Seen};
use super::questions::{item, Choice, Screen, Ui};

/// How an answer is offered: the likely ones first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Likely {
    /// what the user answered for this connector last time
    AsLastTime,
    /// what the device names suggest
    Expected,
    Other,
    /// "nothing / no monitor here"
    Nothing,
}

/// Fills `map.seen` from the answers. `shown`: the signals on air; `remembered`: last time's texts per connector;
/// `likely`: the expected text per connector.
pub(super) fn ask_each_connector(
    ui: &mut Ui<'_>, step: &str, map: &mut Map, shown: &[Seen], remembered: Option<&[String]>, likely: &[Option<String>],
) -> Result<(), String> {
    let count = map.labels.len();
    let mut answered = vec![false; count];
    let mut current = 0;
    loop {
        if current >= count {
            match confirm(ui, step, map, &answered)? {
                Choice::Pick(0) => return Ok(()),
                Choice::Pick(_) => {
                    current = 0;
                    map.seen = vec![None; count];
                    answered = vec![false; count];
                }
                Choice::Left => current = count - 1,
                Choice::Right => {}
            }
            continue;
        }
        let options = options(map, shown, current, remembered, likely);
        let items: Vec<WizardItem> = options.iter().map(|(seen, likely)| option_item(*seen, *likely)).collect();
        let initial = if answered[current] {
            let answer = map.seen[current].as_ref().map(|s| &s.text);
            options.iter().position(|(seen, _)| seen.map(|s| &s.text) == answer).unwrap_or(0)
        } else {
            0
        };
        let pic = CardPicture { labels: map.labels.clone(), clock: map.duo2, below: below(map, &answered, Some(current)), current: Some(current) };
        let text = vec![
            format!(
                "The test pattern is on air. Connector {} of {} from the left (labelled \"{}\"):",
                current + 1,
                count,
                map.labels[current]
            ),
            "look at the monitor plugged into it.".to_string(),
        ];
        let screen = Screen { step: step.into(), text, pic: Some(pic), prompt: "Its monitor shows:".into(), items, initial, arrows: true };
        match ui.select(&screen)? {
            Choice::Pick(i) => {
                map.seen[current] = options[i].0.cloned();
                answered[current] = true;
                current += 1;
            }
            Choice::Left => current = current.saturating_sub(1),
            Choice::Right => current += 1,
        }
    }
}

/// "Is this what the monitors show?" over all connectors.
fn confirm(ui: &mut Ui<'_>, step: &str, map: &Map, answered: &[bool]) -> Result<Choice, String> {
    let pic = CardPicture { labels: map.labels.clone(), clock: map.duo2, below: below(map, answered, None), current: None };
    let items = vec![item("Yes, continue", ""), item("No, go through the connectors again", "")];
    let text = vec!["All connectors answered.".to_string()];
    let prompt = "Is this what the monitors show?".into();
    ui.select(&Screen { step: step.into(), text, pic: Some(pic), prompt, items, initial: 0, arrows: true })
}

/// The answers for a connector: what is on air and not already on another connector, and "nothing"; the likely
/// ones first.
fn options<'a>(
    map: &Map, shown: &'a [Seen], current: usize, remembered: Option<&[String]>, likely: &[Option<String>],
) -> Vec<(Option<&'a Seen>, Likely)> {
    let elsewhere = |text: &str| {
        let on_other = |(q, seen): (usize, &Option<Seen>)| q != current && seen.as_ref().is_some_and(|s| s.text == text);
        map.seen.iter().enumerate().any(on_other)
    };
    let mut options: Vec<Option<&Seen>> = shown.iter().filter(|s| !elsewhere(&s.text)).map(Some).collect();
    options.push(None);
    let last_time = remembered.and_then(|texts| texts.get(current));
    let likelihood = |seen: Option<&Seen>| {
        let text = seen.map_or("", |s| s.text.as_str());
        if last_time.is_some_and(|t| t == text) {
            Likely::AsLastTime
        } else if seen.is_some() && likely[current].as_deref() == Some(text) {
            Likely::Expected
        } else if seen.is_some() {
            Likely::Other
        } else {
            Likely::Nothing
        }
    };
    let mut ranked: Vec<(Option<&Seen>, Likely)> = options.into_iter().map(|seen| (seen, likelihood(seen))).collect();
    ranked.sort_by_key(|(_, likely)| *likely);
    ranked
}

fn option_item(seen: Option<&Seen>, likely: Likely) -> WizardItem {
    let hint = match likely {
        Likely::AsLastTime => "as last time",
        Likely::Expected => "expected",
        Likely::Other | Likely::Nothing => "",
    };
    match seen {
        Some(seen) => item(seen.text.clone(), hint),
        None => item("nothing / no monitor here", if hint.is_empty() { "skip this connector" } else { hint }),
    }
}

/// What the pictogram shows below each connector: the answer, "?" at the current one.
fn below(map: &Map, answered: &[bool], current: Option<usize>) -> Vec<String> {
    (0..map.labels.len())
        .map(|q| {
            if answered[q] {
                map.seen[q].as_ref().map_or("-".to_string(), |s| s.text.clone())
            } else if current == Some(q) {
                "?".to_string()
            } else {
                String::new()
            }
        })
        .collect()
}
