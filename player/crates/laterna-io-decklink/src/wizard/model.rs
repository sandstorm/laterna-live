//! What the wizard knows about the models: the Duo 2's devices and connectors, the profiles' names.

use super::card::Device;

pub(super) fn profile_label(id: &str) -> &'static str {
    match id {
        "4dhd" => "four devices, each SDI its own input or output",
        "2dfd" => "two devices, SDI 1+2 and SDI 3+4 (keyer: fill + key)",
        "2dhd" => "two half-duplex devices",
        "1dfd" => "one full-duplex device",
        "1dhd" => "one half-duplex device",
        _ => "unknown profile",
    }
}

pub(super) fn is_duo2(d: &Device) -> bool {
    d.model.contains("Duo 2")
}

/// "DeckLink Duo (3)" -> 3
pub(super) fn name_number(name: &str) -> Option<u32> {
    name.rsplit_once('(')?.1.strip_suffix(')')?.trim().parse().ok()
}

/// The bracket labels a Duo 2 device sends on (fill first, then key with the keyer), as seen on a real card with
/// the wizard: four devices: "Duo (n)" on label n; two devices: "Duo (1)" fill on 3 + key on 1, "Duo (2)" fill on
/// 4 + key on 2. Only a guess for sorting the wizard's choices; Desktop Video Setup can map them differently.
pub(super) fn connectors(d: &Device, devices: usize) -> Option<Vec<u32>> {
    if !is_duo2(d) {
        return None;
    }
    let n = name_number(&d.name)?;
    match (devices, n) {
        (4, _) => Some(vec![n]),
        (2, 1) => Some(vec![3, 1]),
        (2, 2) => Some(vec![4, 2]),
        _ => None,
    }
}

/// The test pattern's text for a device's signal: "FILL - DUO (1)" / "KEY - DUO (1)" with the keyer, else "DUO (3)".
pub(super) fn signal_text(d: &Device, role: &str) -> String {
    let up = short_name(d).to_uppercase();
    if d.ext_key { format!("{} - {}", role, up) } else { up }
}

/// What --decklink matches on: "Duo (3)" for "DeckLink Duo (3)" (the index order differs from the names).
pub(super) fn short_name(d: &Device) -> String {
    d.name.strip_prefix("DeckLink ").unwrap_or(&d.name).to_string()
}

/// The device can send: playback, and not switched off by the connector mapping (Desktop Video Setup "None").
pub(super) fn usable(d: &Device) -> bool {
    d.playback && d.duplex != "dxin"
}
