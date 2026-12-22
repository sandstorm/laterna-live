//! The Speed Editor's HID reports as typed values: what it sends (keys held, the wheel, the battery) and what it is sent (lights,
//! how the wheel counts). The numbers are those found by Sylvain Munaut (bmd.py of <https://github.com/smunaut/blackmagic-misc>).

use laterna_core::api::speed_editor::SpeedEditorKey::{self, *};
use laterna_core::api::speed_editor::SpeedEditorWheel;

/// A report from the device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Report {
    /// the keys held down now (at most six); sent whenever they change
    Keys(Vec<SpeedEditorKey>),
    /// the wheel in the relative mode: the steps since the last report, clockwise positive
    Jog(i32),
    /// the wheel in the absolute mode: where it stands from where it stood when the mode was set (`QUARTER_TURN` a quarter turn)
    Shuttle(i32),
    /// its battery: charging, 0..100 %
    Battery { charging: bool, level: u8 },
}

/// Reads a report (the first byte its id); None: another one, or too short.
pub fn parse(bytes: &[u8]) -> Option<Report> {
    match bytes {
        [4, keys @ ..] if keys.len() >= 12 => Some(Report::Keys(keys[..12].chunks(2).filter_map(|code| key(u16::from_le_bytes([code[0], code[1]]))).collect())),
        [3, mode, a, b, c, d, ..] => {
            let value = i32::from_le_bytes([*a, *b, *c, *d]);
            Some(if *mode == ABSOLUTE || *mode == 1 { Report::Shuttle(value) } else { Report::Jog(value) })
        }
        [7, charging, level, ..] => Some(Report::Battery { charging: *charging != 0, level: *level }),
        _ => None,
    }
}

/// The keys by their code in report 4.
const KEYS: [(u16, SpeedEditorKey); 43] = [
    (0x01, SmartInsert),
    (0x02, Append),
    (0x03, RippleOverwrite),
    (0x04, CloseUp),
    (0x05, PlaceOnTop),
    (0x06, SourceOverwrite),
    (0x07, In),
    (0x08, Out),
    (0x09, TrimIn),
    (0x0a, TrimOut),
    (0x0b, Roll),
    (0x0c, SlipSource),
    (0x0d, SlipDestination),
    (0x0e, TransitionDuration),
    (0x0f, Cut),
    (0x10, Dissolve),
    (0x11, SmoothCut),
    (0x1a, Source),
    (0x1b, Timeline),
    (0x1c, Shuttle),
    (0x1d, Jog),
    (0x1e, Scroll),
    (0x1f, SyncBin),
    (0x22, Transition),
    (0x25, VideoOnly),
    (0x26, AudioOnly),
    (0x2b, RippleDelete),
    (0x2c, AudioLevel),
    (0x2d, FullView),
    (0x2e, Snap),
    (0x2f, Split),
    (0x30, LiveOverwrite),
    (0x31, Escape),
    (0x33, Cam1),
    (0x34, Cam2),
    (0x35, Cam3),
    (0x36, Cam4),
    (0x37, Cam5),
    (0x38, Cam6),
    (0x39, Cam7),
    (0x3a, Cam8),
    (0x3b, Cam9),
    (0x3c, StopPlay),
];

fn key(code: u16) -> Option<SpeedEditorKey> {
    KEYS.iter().find(|(c, _)| *c == code).map(|(_, key)| *key)
}

/// The keys with a light in report 2, by their bit.
const LIGHTS: [SpeedEditorKey; 18] = [CloseUp, Cut, Dissolve, SmoothCut, Transition, Snap, Cam7, Cam8, Cam9, LiveOverwrite, Cam4, Cam5, Cam6, VideoOnly, Cam1, Cam2, Cam3, AudioOnly];

/// The wheel's mode keys' lights in report 4, by their bit.
const JOG_LIGHTS: [SpeedEditorKey; 3] = [Jog, Shuttle, Scroll];

/// The two reports that light `keys` (those without a light are left out): the keys', then the wheel's mode keys'.
pub fn lights(keys: &[SpeedEditorKey]) -> [Vec<u8>; 2] {
    let bits = |all: &[SpeedEditorKey]| all.iter().enumerate().filter(|(_, key)| keys.contains(key)).fold(0u32, |bits, (bit, _)| bits | 1 << bit);
    let mut leds = vec![2];
    leds.extend(bits(&LIGHTS).to_le_bytes());
    [leds, vec![4, bits(&JOG_LIGHTS) as u8]]
}

/// The wheel's modes in report 3 (bmd.py's `SpeedEditorJogMode`): steps since the last report; where it stands from where it stood
/// when the mode was set, with a small dead band around that (mode 1 has none).
const RELATIVE: u8 = 0;
const ABSOLUTE: u8 = 3;

/// The report that makes the wheel report as `wheel` says; the absolute mode starts at 0 where the wheel stands.
pub fn wheel_mode(wheel: SpeedEditorWheel) -> Vec<u8> {
    let mode = match wheel {
        SpeedEditorWheel::Relative => RELATIVE,
        SpeedEditorWheel::Absolute => ABSOLUTE,
    };
    vec![3, mode, 0, 0, 0, 0, 255]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_keys_held() {
        // CUT and TRIM IN held, four empty places
        let bytes = [4, 0x0f, 0, 0x09, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(parse(&bytes), Some(Report::Keys(vec![Cut, TrimIn])));
        assert_eq!(parse(&[4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]), Some(Report::Keys(vec![])));
        assert_eq!(parse(&[4, 0x3c, 0]), None, "too short");
    }

    #[test]
    fn reads_the_wheel() {
        assert_eq!(parse(&[3, 0, 0x2c, 0x01, 0, 0, 0]), Some(Report::Jog(300)));
        assert_eq!(parse(&[3, 0, 0xfe, 0xff, 0xff, 0xff, 0]), Some(Report::Jog(-2)));
        assert_eq!(parse(&[3, 3, 0x00, 0xf0, 0xff, 0xff, 0]), Some(Report::Shuttle(-4096)), "absolute: where it stands");
        assert_eq!(wheel_mode(SpeedEditorWheel::Absolute), [3, 3, 0, 0, 0, 0, 255]);
        assert_eq!(parse(&[7, 1, 80]), Some(Report::Battery { charging: true, level: 80 }));
        assert_eq!(parse(&[9, 1]), None);
    }

    #[test]
    fn lights_keys_that_have_a_light() {
        let [leds, jog] = lights(&[Cut, Snap, Cam1, AudioOnly, Shuttle, In]);
        assert_eq!(leds, [2, 0b0010_0010, 0b0100_0000, 0b10, 0]);
        assert_eq!(jog, [4, 0b10]);
    }

    #[test]
    fn every_key_has_one_code() {
        let mut keys: Vec<_> = KEYS.iter().map(|(_, key)| *key).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), KEYS.len());
    }
}
