//! A spec names an output: `<device>[:<mode>][:fill|key|fillkey|internal][:psf]` (the README explains the parts).

/// What an output sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// the colours; the card ignores alpha
    Fill,
    /// the alpha as grey
    Key,
    /// the card's external keyer: fill and key on its two connectors from one BGRA frame
    FillKey,
    /// the card's internal keyer, over its own input
    Internal,
}

/// A parsed spec.
#[derive(Debug, PartialEq)]
pub(crate) struct Spec<'a> {
    /// an index or part of the device's display name
    pub device: &'a str,
    /// a DeckLink mode name ("1080p50") or four-character code ("Hp50")
    pub mode: &'a str,
    pub kind: Kind,
    /// 1080p as segmented frames instead of true progressive
    pub psf: bool,
}

impl<'a> Spec<'a> {
    /// Missing parts are device 0, 1080p50, fill; any part that is no kind and not "psf" is the mode.
    pub(crate) fn parse(spec: &'a str) -> Spec<'a> {
        let mut parts = spec.split(':');
        let device = parts.next().filter(|s| !s.is_empty()).unwrap_or("0");
        let mut parsed = Spec { device, mode: "1080p50", kind: Kind::Fill, psf: false };
        for part in parts {
            match part {
                "fill" => parsed.kind = Kind::Fill,
                "key" => parsed.kind = Kind::Key,
                "fillkey" => parsed.kind = Kind::FillKey,
                "internal" => parsed.kind = Kind::Internal,
                "psf" => parsed.psf = true,
                "" => {}
                mode => parsed.mode = mode,
            }
        }
        parsed
    }

    /// The shim's keying number: 0 none, 1 external keyer, 2 internal keyer.
    pub(crate) fn keying(&self) -> i32 {
        match self.kind {
            Kind::FillKey => 1,
            Kind::Internal => 2,
            Kind::Fill | Kind::Key => 0,
        }
    }

    /// The card's keyer makes the key, so a playback group is not needed to keep fill and key together.
    pub(crate) fn uses_keyer(&self) -> bool {
        matches!(self.kind, Kind::FillKey | Kind::Internal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_in_any_order() {
        assert_eq!(Spec::parse(""), Spec { device: "0", mode: "1080p50", kind: Kind::Fill, psf: false });
        assert_eq!(Spec::parse("Duo (2):key:1080p25:psf"), Spec { device: "Duo (2)", mode: "1080p25", kind: Kind::Key, psf: true });
        assert_eq!(Spec::parse("1::fillkey").keying(), 1);
    }
}
