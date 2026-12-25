//! What the questions decided: the outputs to open, and where their cables go.

use laterna_core::show::routing::decklink_spec::DeckLinkSignal;

use super::card::Device;
use super::identify::Map;
use super::model::{name_number, usable};

/// What should come out (step 3).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Goal {
    /// fill + key from the card's keyer
    Keyer,
    /// fill + key as two separate outputs
    Separate,
    /// only the picture
    FillOnly,
}

impl Goal {
    /// In the order the question offers them.
    pub(super) const ALL: [Goal; 3] = [Goal::Keyer, Goal::Separate, Goal::FillOnly];

    /// The name in the result (`WizardResult::goal`).
    pub(super) fn name(self) -> &'static str {
        match self {
            Goal::Keyer => "synced",
            Goal::Separate => "separate",
            Goal::FillOnly => "fill",
        }
    }
}

/// One output to open.
#[derive(Clone)]
pub(super) struct Out {
    pub(super) device: Device,
    pub(super) signal: DeckLinkSignal,
}

/// What came out of the questions.
pub(super) struct Outcome {
    pub(super) map: Map,
    pub(super) mode: String,
    pub(super) goal: Goal,
    pub(super) outs: Vec<Out>,
    /// per connector: the monitor input its cable goes to
    pub(super) below: Vec<String>,
    /// the same in words, a line per cable
    pub(super) lines: Vec<String>,
}

impl Outcome {
    pub(super) fn new(map: Map, mode: String, goal: Goal, devices: &[Device]) -> Result<Outcome, String> {
        let outs = outputs(goal, &devices_in_order(&map, devices))?;
        let (below, lines) = cables(&map, &outs);
        Ok(Outcome { map, mode, goal, outs, below, lines })
    }

    /// What each connector sends.
    pub(super) fn found(&self) -> Vec<String> {
        self.map.seen.iter().map(|seen| seen.as_ref().map_or("-".to_string(), |s| s.text.clone())).collect()
    }
}

/// The devices that can send, in the order of their fill connectors left to right; untested: by their names' numbers.
fn devices_in_order<'a>(map: &Map, devices: &'a [Device]) -> Vec<&'a Device> {
    let usable_devices = devices.iter().filter(|d| usable(d));
    if map.tested {
        let mut placed: Vec<(usize, &Device)> =
            usable_devices.filter_map(|device| map.at(device.index, "FILL").map(|position| (position, device))).collect();
        placed.sort_by_key(|(position, _)| *position);
        placed.into_iter().map(|(_, device)| device).collect()
    } else {
        let mut by_name: Vec<&Device> = usable_devices.collect();
        by_name.sort_by_key(|device| name_number(&device.name).unwrap_or(99));
        by_name
    }
}

fn outputs(goal: Goal, order: &[&Device]) -> Result<Vec<Out>, String> {
    Ok(match goal {
        Goal::Keyer => {
            let keyer = order.iter().find(|d| d.ext_key).ok_or("no output with the keyer seen")?;
            vec![Out { device: (*keyer).clone(), signal: DeckLinkSignal::FillKey }]
        }
        Goal::Separate => {
            if order.len() < 2 {
                return Err("fill + key needs two outputs, and fewer were seen: connect monitors to two connectors and run again".into());
            }
            vec![Out { device: order[0].clone(), signal: DeckLinkSignal::Fill }, Out { device: order[1].clone(), signal: DeckLinkSignal::Key }]
        }
        Goal::FillOnly => {
            let first = order.first().ok_or("no output seen")?;
            vec![Out { device: (*first).clone(), signal: DeckLinkSignal::Fill }]
        }
    })
}

/// Where each cable goes: per connector the monitor input (for the pictogram), and a line per cable.
fn cables(map: &Map, outs: &[Out]) -> (Vec<String>, Vec<String>) {
    let mut below = vec!["-".to_string(); map.labels.len()];
    let mut lines = vec![];
    for out in outs {
        // (what the cable carries, the role of the connector it comes from)
        let roles: &[(&str, &str)] = match out.signal {
            DeckLinkSignal::FillKey => &[("FILL", "FILL"), ("KEY", "KEY")],
            // a separate key output sends on the device's own connector
            DeckLinkSignal::Key => &[("KEY", "FILL")],
            _ => &[("FILL", "FILL")],
        };
        for (what, role) in roles {
            match map.at(out.device.index, role) {
                Some(position) => {
                    below[position] = format!("{} monitor", what);
                    lines.push(format!(
                        "  {:<4}  connector {} from the left (labelled \"{}\")  ->  {} input of the mixer   [{}]",
                        what,
                        position + 1,
                        map.labels[position],
                        what.to_lowercase(),
                        out.device.name
                    ));
                }
                None => lines.push(format!(
                    "  {:<4}  connector not known{}   [{}]",
                    what,
                    if map.tested { " (skipped): run again with a monitor on it" } else { "" },
                    out.device.name
                )),
            }
        }
    }
    (below, lines)
}
