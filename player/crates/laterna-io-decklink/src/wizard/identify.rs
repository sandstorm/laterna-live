//! Step 1, connectors: which device and role each connector sends, seen on the monitors with a test pattern, or
//! expected from the device names (Duo 2) when the user skips the test.

use laterna_core::show::routing::decklink_spec::{DeckLinkDevice, DeckLinkMode, DeckLinkSignal, DeckLinkSpec, Psf};

use super::card::{Card, Device};
use super::each_connector::ask_each_connector;
use super::memory::{memory_key, recall, remember};
use super::model::{is_duo2, short_name, signal_text, usable};
use super::pictogram::bracket_labels;
use super::questions::{item, Screen, Ui};
use super::test_pattern::{test_pattern, PatternItem};

/// One connector's signal: device index and role ("FILL", or "KEY" from the keyer), and the test pattern's text.
#[derive(Clone)]
pub(super) struct Seen {
    pub(super) device: usize,
    pub(super) role: &'static str,
    pub(super) text: String,
}

/// What is where, connector by connector from left to right.
pub(super) struct Map {
    pub(super) labels: Vec<String>,
    pub(super) duo2: bool,
    pub(super) seen: Vec<Option<Seen>>,
    /// seen on the monitors, not only expected
    pub(super) tested: bool,
}

impl Map {
    /// The connector that sends a device's role.
    pub(super) fn at(&self, device: usize, role: &str) -> Option<usize> {
        self.seen.iter().position(|seen| seen.as_ref().is_some_and(|s| s.device == device && s.role == role))
    }

    /// The test pattern's text on each connector, "" where nothing was seen.
    fn texts(&self) -> Vec<String> {
        self.seen.iter().map(|seen| seen.as_ref().map_or(String::new(), |s| s.text.clone())).collect()
    }
}

/// What the device names suggest (Duo 2): per connector position, (device, role, its test pattern text).
pub(super) fn expected(devices: &[Device], labels: &[String]) -> Vec<Option<Seen>> {
    let mut seen = vec![None; labels.len()];
    for device in devices.iter().filter(|d| usable(d)) {
        for (k, number) in device.connectors.iter().flatten().enumerate() {
            let role = if k == 0 { "FILL" } else { "KEY" };
            if let Some(position) = labels.iter().position(|label| *label == number.to_string()) {
                seen[position] = Some(Seen { device: device.index, role, text: signal_text(device, role) });
            }
        }
    }
    seen
}

/// The roles a device sends: fill, and key when it has the keyer.
fn roles(device: &Device) -> Vec<&'static str> {
    if device.ext_key {
        vec!["FILL", "KEY"]
    } else {
        vec!["FILL"]
    }
}

/// The test pattern's format: one every SDI monitor shows and, when a device has the keyer, that the keyer can use.
fn pattern_mode(card: &Card, active: &[&Device]) -> String {
    let modes = card.modes(active[0]);
    let any_keyer = active.iter().any(|d| d.ext_key);
    let prefer: &[&str] = if any_keyer { &["1080p25", "1080i50"] } else { &["1080p50", "1080p25"] };
    let offered = |mode: &str| modes.iter().any(|(name, keyer)| name == mode && (*keyer || !any_keyer));
    if let Some(mode) = prefer.iter().find(|mode| offered(mode)) {
        return mode.to_string();
    }
    let first_with_keyer = modes.iter().find(|(_, keyer)| *keyer);
    first_with_keyer.map_or_else(|| "1080p25".into(), |(name, _)| name.clone())
}

/// Whether to show the test pattern now.
fn ask_to_test(ui: &mut Ui<'_>, step: &str, intro: &[String], mode: &str) -> Result<bool, String> {
    let mut text = intro.to_vec();
    text.push("Which connector a device sends on depends on Blackmagic Desktop Video Setup (Connectors tab), so the wizard doesn't guess: every output shows a test pattern with its name, and you say, connector by connector from left to right, what the monitor plugged into it shows.".to_string());
    let items = vec![item("Yes, show it", "then say what each monitor shows"), item("No, skip", "use the expected mapping, not checked")];
    let prompt = format!("Show the test pattern ({}) on all outputs now?", mode);
    Ok(ui.pick(&Screen { step: step.into(), text, pic: None, prompt, items, initial: 0, arrows: false })? == 0)
}

/// Shows a test pattern with its name on every output of the card and asks, connector by connector from left to
/// right, what the monitor there shows. Without the test: what the device names suggest (Duo 2), unchecked.
pub(super) fn identify(
    card: &Card, devices: &[Device], ui: &mut Ui<'_>, out_dir: Option<&str>, simulated: bool, step: &str, intro: &[String],
) -> Result<Map, String> {
    let active: Vec<&Device> = devices.iter().filter(|d| usable(d)).collect();
    if active.is_empty() {
        return Err("no device of the card can send in this configuration (Desktop Video Setup > Connectors)".into());
    }
    let duo2 = is_duo2(active[0]);
    let mode = pattern_mode(card, &active);
    let labels = bracket_labels(duo2, active.iter().map(|d| roles(d).len()).sum());
    let count = labels.len();
    let mut map = Map { labels, duo2, seen: vec![None; count], tested: false };

    if !ask_to_test(ui, step, intro, &mode)? {
        if duo2 {
            map.seen = expected(devices, &map.labels);
        }
        return Ok(map);
    }

    let pattern_items: Vec<PatternItem> = active
        .iter()
        .map(|device| {
            let signal = if device.ext_key { DeckLinkSignal::FillKey } else { DeckLinkSignal::Fill };
            PatternItem {
                spec: DeckLinkSpec { device: DeckLinkDevice(short_name(device)), mode: DeckLinkMode(mode.clone()), signal, psf: Psf(false) },
                fill: signal_text(device, "FILL"),
                key: if device.ext_key { signal_text(device, "KEY") } else { String::new() },
            }
        })
        .collect();
    let (on_air, on_air_items, notes) = test_pattern(pattern_items, simulated, out_dir)?;
    for note in notes {
        ui.note(note);
    }
    let shown: Vec<Seen> = active
        .iter()
        .enumerate()
        .filter(|(i, _)| on_air_items.contains(i))
        .flat_map(|(_, device)| {
            roles(device).into_iter().map(|role| Seen { device: device.index, role, text: signal_text(device, role) })
        })
        .collect();

    let memory_key = memory_key(devices);
    let remembered = ui.memory.and_then(|file| recall(file, &memory_key));
    let likely: Vec<Option<String>> = if duo2 {
        expected(devices, &map.labels).into_iter().map(|seen| seen.map(|s| s.text)).collect()
    } else {
        vec![None; count]
    };
    ask_each_connector(ui, step, &mut map, &shown, remembered.as_deref(), &likely)?;
    on_air.stop()?;
    map.tested = true;
    // a simulated card has the real one's name: its answers would be offered for the real card
    if !simulated {
        if let Some(file) = ui.memory {
            remember(file, &memory_key, &map.texts());
        }
    }
    if map.seen.iter().all(|s| s.is_none()) {
        ui.note(format!("Nothing seen: check that the monitors take {} and the connector mapping in Desktop Video Setup.", mode));
    }
    Ok(map)
}
