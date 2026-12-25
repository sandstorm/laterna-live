//! `DeckLinkSpec`: a DeckLink output, by its device, mode and signal.

use std::fmt::{Display, Formatter};

use serde::{Deserialize, Serialize};

/// A DeckLink output. As text, on the command line, in show.json and in the pages: `<device>[:<mode>][:fill|key|fillkey|internal][:psf]`,
/// "0:1080p50:fill". Missing parts are device 0, 1080p50, fill; any part that is no signal and not "psf" is the mode.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub struct DeckLinkSpec {
    pub device: DeckLinkDevice,
    pub mode: DeckLinkMode,
    pub signal: DeckLinkSignal,
    pub psf: Psf,
}

/// A device of a card: its index, or part of its display name.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct DeckLinkDevice(pub String);

/// A mode by its DeckLink name ("1080p50") or four-character code ("Hp50").
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct DeckLinkMode(pub String);

/// 1080p as segmented frames (true) instead of true progressive.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Psf(pub bool);

/// What a DeckLink output sends.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum DeckLinkSignal {
    /// the colours; the card ignores alpha
    Fill,
    /// the alpha as grey
    Key,
    /// the card's external keyer: fill and key on its two connectors from one BGRA frame
    FillKey,
    /// the card's internal keyer, over its own input
    Internal,
}

impl DeckLinkSignal {
    const ALL: [DeckLinkSignal; 4] = [DeckLinkSignal::Fill, DeckLinkSignal::Key, DeckLinkSignal::FillKey, DeckLinkSignal::Internal];

    /// As a spec has it.
    fn name(self) -> &'static str {
        match self {
            DeckLinkSignal::Fill => "fill",
            DeckLinkSignal::Key => "key",
            DeckLinkSignal::FillKey => "fillkey",
            DeckLinkSignal::Internal => "internal",
        }
    }
}

impl From<&str> for DeckLinkSpec {
    fn from(text: &str) -> DeckLinkSpec {
        let mut parts = text.split(':').map(str::trim);
        let device = parts.next().filter(|device| !device.is_empty()).unwrap_or("0");
        let mut spec = DeckLinkSpec { device: DeckLinkDevice(device.into()), mode: DeckLinkMode("1080p50".into()), signal: DeckLinkSignal::Fill, psf: Psf(false) };
        for part in parts.filter(|part| !part.is_empty()) {
            match DeckLinkSignal::ALL.into_iter().find(|signal| signal.name() == part) {
                Some(signal) => spec.signal = signal,
                None if part == "psf" => spec.psf = Psf(true),
                None => spec.mode = DeckLinkMode(part.into()),
            }
        }
        spec
    }
}

impl From<String> for DeckLinkSpec {
    fn from(text: String) -> DeckLinkSpec {
        text.as_str().into()
    }
}

impl From<DeckLinkSpec> for String {
    fn from(spec: DeckLinkSpec) -> String {
        spec.to_string()
    }
}

impl Display for DeckLinkSpec {
    fn fmt(&self, f: &mut Formatter) -> std::fmt::Result {
        write!(f, "{}:{}:{}{}", self.device.0, self.mode.0, self.signal.name(), if self.psf.0 { ":psf" } else { "" })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_in_any_order() {
        let spec = |device: &str, mode: &str, signal, psf| DeckLinkSpec { device: DeckLinkDevice(device.into()), mode: DeckLinkMode(mode.into()), signal, psf: Psf(psf) };
        assert_eq!(DeckLinkSpec::from(""), spec("0", "1080p50", DeckLinkSignal::Fill, false));
        assert_eq!(DeckLinkSpec::from("Duo (2):key:1080p25:psf"), spec("Duo (2)", "1080p25", DeckLinkSignal::Key, true));
        assert_eq!(DeckLinkSpec::from("1::fillkey"), spec("1", "1080p50", DeckLinkSignal::FillKey, false));
        assert_eq!(DeckLinkSpec::from(":Hp50"), "0:Hp50:fill".into(), "without a device: the first");
    }

    #[test]
    fn as_text() {
        for text in ["0:1080p50:fill", "Duo (2):1080p25:key:psf", "1:1080i50:fillkey", "1:1080i50:internal"] {
            assert_eq!(DeckLinkSpec::from(text).to_string(), text);
        }
    }
}
