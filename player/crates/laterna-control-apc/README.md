# laterna-control-apc

**The Akai APC Mini MK2 as a show's controller: pads cue and take, faders move a scene's values.**

An adapter: it operates the show only through laterna-core's `Command`s and reads it only from its `Snapshot`.

## MIDI controllers, briefly

The APC Mini MK2 is a USB MIDI device: 8 × 8 pads with RGB LEDs, round buttons along the right and the bottom, nine
faders. It speaks MIDI: every message is three bytes, a status byte (what, on which of 16 channels) and two data bytes.

```
press pad 0 (bottom left):     [0x90, 0x00, 0x7F]    note on, note 0, velocity 127
let go of it:                  [0x80, 0x00, 0x00]    note off
move fader 1 halfway:          [0xB0, 0x30, 0x40]    control change, controller 0x30, value 64 of 127
light pad 0 red, full:         [0x96, 0x00, 0x05]    (sent to the device) channel 6 = full brightness, velocity 5 = red
```

So the device has no idea of a show: it reports presses and positions, and shows whatever colours it is sent.
`src/device.rs` turns those bytes into typed values and back:

```rust
use laterna_control_apc::device::{self, Colour, Input, Led, Light};

assert_eq!(device::parse(&[0x90, 0x00, 0x7F]), Some(Input::Pad { row: 7, col: 0, down: true })); // rows count from the top
assert_eq!(device::parse(&[0xB0, 0x30, 0x40]), Some(Input::Fader { index: 0, value: 64.0 / 127.0 }));
assert_eq!(device::encode(&Led::Pad { row: 7, col: 0, light: Light::On(Colour::Red) }), [0x96, 0x00, 0x05]);
```

## Core Idea

```
  MIDI in ──► device.rs ──► Input ──► layout/input.rs: ApcMemory::input ──► Command ──► SwitcherHandle::send
                (parse)                (+ pickup.rs: the faders)            (CUT, cue, a value, …)
  every 15 ms:
  SwitcherHandle::snapshot() ──► ApcMemory::tick        ──► Command (a preset pad held 0.6 s: store)
                     ├─► ApcMemory::controller  ──► ControllerView ──► Command::Show (when it changed)
                     └─► ApcMemory::leds        ──► Led ──► device.rs: Device::show (encode, changes only) ──► MIDI out
```

`device.rs` knows MIDI and nothing of the show; `layout/` knows the show and no MIDI bytes. `lib.rs` connects
them: it looks for the device every 2 s and runs the loop above while it is there.

The layout (rows top to bottom): the bank, SEL, DSK 1, DSK 2, PGM, PVW, then two rows of the SEL scene's presets.
Columns are the scenes of the bank the active ME shows: 1 to 8, and 9 to 16 while Shift is held; so are the faders'
sliders. `src/layout/grid.rs` documents every pad and button.

A fader takes over only once it reaches the value it moves (pickup), so a fader left somewhere else never makes a
value jump. Until then `ControllerView` says where it is.

## Input

```rust
let (handle, inbox) = laterna_core::api::handle::pair(); // or a running show's SwitcherHandle
let apc = laterna_control_apc::start(handle); // looks for the device every 2 s
// … the show runs …
drop(apc); // stops, the device goes dark
```

The device may come and go while it runs (the log says so: "controller: APC mini mk2", "controller gone").

## Output

```rust
use laterna_core::api::command::{Command, Inbound, InternalCommand};

for c in inbox.commands() {
    match c {
        Inbound::Command(Command::Me(me, c)) => {}     // the active ME: Cut, Auto, Cue, Program, Dsk { k, Arm | Auto }, Brightness (0..1)
        Inbound::Command(Command::Scene(id, c)) => {} // the SEL scene: SetValue, Hue, CycleAnimation, StorePreset (1..), RecallPreset, Randomize, Reset
        Inbound::Command(Command::Show(c)) => {}       // Select, ActiveMe, Bank, Beat(Tap)
        Inbound::Internal(InternalCommand::Controller(v)) => {} // when it changed: v.faders[k] label, value 0..1, hardware (where the fader is), picked_up
        _ => {}
    }
}
```

Once the device is gone, `ControllerView::default()`.

On the device's LEDs: tally (PGM red, PVW green; a key red on air, green when it comes with the next take, blinking red when
it goes with it), SEL blue, presets that hold something blue, the bank shown white, TAP on the beat.

## Example: a show that only logs what the controller asks for

```rust
use laterna_core::api::handle;
use laterna_core::api::snapshot::{MeSnapshot, Snapshot};

let (show, inbox) = handle::pair();
// what the controller shows: one ME "LED", no scenes (a CommandInbox publishes the whole show, every frame)
inbox.publish(Snapshot { mes: vec![MeSnapshot { name: "LED".into(), ..Default::default() }], ..Default::default() });
let _apc = laterna_control_apc::start(show);
for _ in 0..100 {
    for c in inbox.commands() {
        println!("{:?}", c); // e.g. Me(MeId(0), Cut)
    }
    std::thread::sleep(std::time::Duration::from_millis(50));
}
```

On Linux midir needs ALSA (`libasound2-dev`).
