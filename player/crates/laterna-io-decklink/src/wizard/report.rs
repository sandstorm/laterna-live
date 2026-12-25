//! The card as text: its configuration and, for a Duo 2, the connectors expected.

use laterna_core::api::wizard::CardPicture;

use super::card::{Device, Card};
use super::identify::expected;
use super::model::{is_duo2, profile_label, usable};
use super::pictogram::{bracket_labels, plain};

/// The card as configured, as text lines.
pub(super) fn state_lines(devices: &[Device]) -> Vec<String> {
    let profiles: Vec<String> =
        devices[0].profiles.iter().map(|(p, active)| if *active { format!("{} (active)", p) } else { p.clone() }).collect();
    let mut out = vec![format!("Card: {}, {} devices, profile {}: {}", devices[0].model, devices.len(), devices[0].profile, profile_label(&devices[0].profile))];
    if !profiles.is_empty() {
        out.push(format!("Profiles the card offers: {}", profiles.join(", ")));
    }
    for d in devices {
        out.push(format!(
            "  {}{}{}",
            d.name,
            if d.ext_key { "   keyer: fill + key" } else { "" },
            if usable(d) { "" } else { "   (no connector in this configuration)" }
        ));
    }
    out
}

/// `laterna devices decklink`: the card and its expected connectors after the mode list.
pub fn print_card() {
    let devices = Card::Driver.devices();
    if devices.is_empty() {
        return;
    }
    println!();
    for l in state_lines(&devices) {
        println!("{}", l);
    }
    if is_duo2(&devices[0]) {
        let labels = bracket_labels(true, 4);
        let seen = expected(&devices, &labels);
        let below = seen.iter().map(|s| s.as_ref().map_or("-".to_string(), |s| s.text.clone())).collect();
        println!("\nExpected connectors (Desktop Video Setup can route differently; Setup in the Web UI checks it):\n");
        println!("{}", plain(&CardPicture { labels, clock: true, below, current: None }));
    }
}
