//! The APC Mini MK2 on its own: presses and fader moves as `Input`, its lights as `Led`, over MIDI.
//!
//! MIDI: pads are notes 0..63 from the bottom left; a pad's LED is a note-on with the colour as velocity (`Colour`'s
//! palette) and the brightness / blink as the channel. The round buttons are notes 0x64.. (bottom, `Track`) and
//! 0x70.. (right, `Scene`), LED velocity 0 off, 1 on, 2 blink; Shift is 0x7A. Faders are CC 0x30..0x38.

use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

use midir::{MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};

/// the device's MIDI port names contain this (lower case)
const PORT: &str = "apc mini mk2";

const TRACK: u8 = 0x64;
const SCENE: u8 = 0x70;
const SHIFT: u8 = 0x7A;
const FADER: u8 = 0x30;
/// pad LEDs: the channel says how bright
const FULL: u8 = 6; // 100 %
const DIM: u8 = 1; // 25 %
const BLINK: u8 = 14; // 1/4

pub const FADERS: usize = 9;

/// A round button, as Akai names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Button {
    /// the bottom row, over the faders, 0..8 from the left
    Track(u8),
    /// the right column, 0..8 from the top
    Scene(u8),
    Shift,
}

/// What the device reports. Rows count from the top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    Pad { row: usize, col: usize, down: bool },
    Button { button: Button, down: bool },
    /// 0..9 from the left, 0..1 from the bottom
    Fader { index: usize, value: f64 },
}

/// A pad's colour (its velocity in the device's palette).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colour {
    Grey = 118, // #757575
    White = 3,
    Red = 5,
    Orange = 9,
    Green = 21,
    Blue = 45,
    Purple = 53,
}

/// A pad's light: at full brightness (readable in daylight and in the dark), or dimmed beside one at full (the banks not shown).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light {
    Off,
    On(Colour),
    Blink(Colour),
    Dim(Colour),
}

/// A round button's light: one colour, set by the device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonLight {
    Off = 0,
    On = 1,
    Blink = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Led {
    Pad { row: usize, col: usize, light: Light },
    Button(Button, ButtonLight),
}

fn pad_note(row: usize, col: usize) -> u8 {
    ((7 - row) * 8 + col) as u8
}

fn button_note(b: Button) -> u8 {
    match b {
        Button::Track(k) => TRACK + k,
        Button::Scene(k) => SCENE + k,
        Button::Shift => SHIFT,
    }
}

/// One MIDI message from the device as what happened; `None` for anything else.
pub fn parse(m: &[u8]) -> Option<Input> {
    let (&status, &d1, &d2) = (m.first()?, m.get(1)?, m.get(2)?);
    let down = match status & 0xF0 {
        0x90 => d2 > 0,
        0x80 => false,
        0xB0 if (FADER..FADER + FADERS as u8).contains(&d1) => return Some(Input::Fader { index: (d1 - FADER) as usize, value: d2 as f64 / 127.0 }),
        _ => return None,
    };
    let button = match d1 {
        0..=63 => return Some(Input::Pad { row: 7 - d1 as usize / 8, col: d1 as usize % 8, down }),
        n if (TRACK..TRACK + 8).contains(&n) => Button::Track(n - TRACK),
        n if (SCENE..SCENE + 8).contains(&n) => Button::Scene(n - SCENE),
        SHIFT => Button::Shift,
        _ => return None,
    };
    Some(Input::Button { button, down })
}

/// The MIDI message that sets one LED.
pub fn encode(led: &Led) -> [u8; 3] {
    match *led {
        Led::Pad { row, col, light } => {
            let (ch, vel) = match light {
                Light::Off => (0, 0),
                Light::On(c) => (FULL, c as u8),
                Light::Blink(c) => (BLINK, c as u8),
                Light::Dim(c) => (DIM, c as u8),
            };
            [0x90 | ch, pad_note(row, col), vel]
        }
        Led::Button(b, light) => [0x90, button_note(b), light as u8],
    }
}

/// Sees whether the device is plugged in: one MIDI client, kept as long as the controller's thread runs. CoreMIDI tells the thread
/// that made the process' first client what was plugged in, on its run loop: `wait` lets it.
pub struct Finder(MidiInput);

impl Finder {
    pub fn new() -> Result<Finder, String> {
        MidiInput::new("laterna scan").map(Finder).map_err(|e| e.to_string())
    }

    /// Whether the device is plugged in now.
    pub fn is_present(&self) -> bool {
        self.0.ports().iter().filter_map(|p| self.0.port_name(p).ok()).any(|n| n.to_lowercase().contains(PORT))
    }

    /// Sleeps for `time`, hearing meanwhile what is plugged in.
    pub fn wait(&self, time: Duration) {
        let end = Instant::now() + time;
        #[cfg(target_os = "macos")]
        {
            use core_foundation::runloop::{kCFRunLoopDefaultMode, CFRunLoop};
            CFRunLoop::run_in_mode(unsafe { kCFRunLoopDefaultMode }, time, false);
        }
        // (a run loop with nothing to hear returns at once)
        std::thread::sleep(end.saturating_duration_since(Instant::now()));
    }
}

/// The device, open: its inputs arrive on a MIDI thread and wait for `inputs`.
pub struct Device {
    name: String,
    _input: MidiInputConnection<()>,
    out: MidiOutputConnection,
    rx: Receiver<Vec<u8>>,
    /// the message last sent to each LED, by note
    lit: HashMap<u8, [u8; 3]>,
}

impl Device {
    /// The device's control port (pads, buttons, faders), "… Control" where it has several.
    pub fn open() -> Result<Device, String> {
        let pick = |names: Vec<String>| -> Option<usize> {
            let cands: Vec<usize> = (0..names.len()).filter(|&i| names[i].to_lowercase().contains(PORT)).collect();
            cands.iter().copied().find(|&i| names[i].to_lowercase().contains("control")).or(cands.first().copied())
        };
        let input = MidiInput::new("laterna").map_err(|e| e.to_string())?;
        let ins = input.ports();
        let i = pick(ins.iter().map(|p| input.port_name(p).unwrap_or_default()).collect()).ok_or("no input port")?;
        let name = input.port_name(&ins[i]).unwrap_or_default();
        let output = MidiOutput::new("laterna").map_err(|e| e.to_string())?;
        let outs = output.ports();
        let o = pick(outs.iter().map(|p| output.port_name(p).unwrap_or_default()).collect()).ok_or("no output port")?;
        let (tx, rx) = channel();
        let _input = input.connect(&ins[i], "laterna-in", move |_, m, _| drop(tx.send(m.to_vec())), ()).map_err(|e| e.to_string())?;
        let out = output.connect(&outs[o], "laterna-out").map_err(|e| e.to_string())?;
        Ok(Device { name, _input, out, rx, lit: HashMap::new() })
    }

    /// The MIDI port's name, e.g. "APC mini mk2 Control".
    pub fn name(&self) -> &str {
        &self.name
    }

    /// What happened since the last call.
    pub fn inputs(&self) -> impl Iterator<Item = Input> + '_ {
        self.rx.try_iter().filter_map(|m| parse(&m))
    }

    /// Sets these LEDs; sends only those that changed.
    pub fn show(&mut self, leds: &[Led]) {
        for led in leds {
            let m = encode(led);
            if self.lit.get(&m[1]) != Some(&m) {
                let _ = self.out.send(&m);
                self.lit.insert(m[1], m);
            }
        }
    }

    /// Every LED is sent again with the next `show`: one that was sent before the device was ready, it never took.
    pub fn send_all_again(&mut self) {
        self.lit.clear();
    }

    /// Every LED off.
    pub fn dark(&mut self) {
        for note in (0..64).chain(TRACK..TRACK + 8).chain(SCENE..SCENE + 8) {
            let _ = self.out.send(&[0x90, note, 0]);
        }
        self.lit.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midi_as_inputs() {
        assert_eq!(parse(&[0x90, 0x00, 0x7F]), Some(Input::Pad { row: 7, col: 0, down: true }), "pad 0 is bottom left");
        assert_eq!(parse(&[0x90, 63, 0x7F]), Some(Input::Pad { row: 0, col: 7, down: true }));
        assert_eq!(parse(&[0x80, 0x00, 0x00]), Some(Input::Pad { row: 7, col: 0, down: false }));
        assert_eq!(parse(&[0x90, 0x00, 0x00]), Some(Input::Pad { row: 7, col: 0, down: false }), "note on, velocity 0: let go");
        assert_eq!(parse(&[0x90, 0x64, 0x7F]), Some(Input::Button { button: Button::Track(0), down: true }));
        assert_eq!(parse(&[0x90, 0x74, 0x7F]), Some(Input::Button { button: Button::Scene(4), down: true }));
        assert_eq!(parse(&[0x80, 0x7A, 0x00]), Some(Input::Button { button: Button::Shift, down: false }));
        assert_eq!(parse(&[0xB0, 0x38, 127]), Some(Input::Fader { index: 8, value: 1.0 }));
        assert_eq!(parse(&[0xB0, 0x39, 127]), None, "no tenth fader");
        assert_eq!(parse(&[0x90, 0x6C, 0x7F]), None, "between the rows of buttons");
        assert_eq!(parse(&[0xF8]), None, "MIDI clock");
    }

    #[test]
    fn leds_as_midi() {
        assert_eq!(encode(&Led::Pad { row: 7, col: 0, light: Light::On(Colour::Red) }), [0x96, 0x00, 5]);
        assert_eq!(encode(&Led::Pad { row: 0, col: 7, light: Light::Blink(Colour::Red) }), [0x9E, 63, 5]);
        assert_eq!(encode(&Led::Pad { row: 3, col: 3, light: Light::Off }), [0x90, 35, 0]);
        assert_eq!(encode(&Led::Pad { row: 7, col: 1, light: Light::Dim(Colour::Green) }), [0x91, 0x01, 21]);
        assert_eq!(encode(&Led::Button(Button::Scene(4), ButtonLight::On)), [0x90, 0x74, 1]);
        assert_eq!(encode(&Led::Button(Button::Track(7), ButtonLight::Blink)), [0x90, 0x6B, 2]);
        assert_eq!(encode(&Led::Button(Button::Track(7), ButtonLight::Off)), [0x90, 0x6B, 0]);
    }

    /// A pad or button lit and pressed is the same place.
    #[test]
    fn leds_and_inputs_share_their_notes() {
        for row in 0..8 {
            for col in 0..8 {
                let [_, note, _] = encode(&Led::Pad { row, col, light: Light::Off });
                assert_eq!(parse(&[0x90, note, 127]), Some(Input::Pad { row, col, down: true }));
            }
        }
        for b in (0..8).map(Button::Track).chain((0..8).map(Button::Scene)) {
            let [_, note, _] = encode(&Led::Button(b, ButtonLight::On));
            assert_eq!(parse(&[0x90, note, 127]), Some(Input::Button { button: b, down: true }));
        }
    }
}
