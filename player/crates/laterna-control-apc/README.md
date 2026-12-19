# laterna-control-apc

**The Akai APC Mini MK2 as the switcher's controller: pads cue and take, faders move a scene's values.**

An adapter: it operates the switcher only through laterna-core's `Command`s and reads it only from its `Snapshot`.

## MIDI controllers, briefly

The APC Mini MK2 is a USB MIDI device: 8 × 8 pads with RGB LEDs, round buttons along the right and the bottom, nine
faders. It speaks MIDI: every message is three bytes, a status byte (what, on which of 16 channels) and two data bytes.

```
press pad 0 (bottom left):     [0x90, 0x00, 0x7F]    note on, note 0, velocity 127
let go of it:                  [0x80, 0x00, 0x00]    note off
move fader 1 halfway:          [0xB0, 0x30, 0x40]    control change, controller 0x30, value 64 of 127
light pad 0 red, full:         [0x96, 0x00, 0x05]    (sent to the device) channel 6 = full brightness, velocity 5 = red
```

So the device has no idea of a switcher: it reports presses and positions, and shows whatever colours it is sent.
The meaning (which pad is which scene, what is lit) comes from here.

## Core Idea

```
            midir: MIDI in ──► Surface::midi ──► pad / button / fader ──► Command ──► Handle::send
  every 15 ms                                                                       (CUT, cue, a value, …)
     │
     └► Handle::snapshot() ──► ApcView (the active ME's layer, the SEL scene) ──► leds_of ──► MIDI out (changes only)
                                                                              └► ControllerView ──► Command::Show
                                                                                 (the page and the multiview show the faders)
```

The layout (rows top to bottom): the layer, SEL, KEY 1, KEY 2, PGM, PVW, then two rows of the SEL scene's presets.
Columns are the scenes of the layer the active ME shows, as on the control page. `src/lib.rs` documents every pad
and button.

A fader takes over only once it reaches the value it moves (pickup), so a fader left somewhere else never makes a
value jump. Until then the page and the multiview show where it is.

## Input

```rust
let (handle, owner) = laterna_core::handle::pair(); // in the switcher: its own Handle
let apc = laterna_control_apc::start(handle, |s| eprintln!("{}", s)); // looks for the device every 2 s
// … the show runs …
drop(apc); // stops, the device goes dark
```

The device may come and go while the switcher runs (`say` tells: "controller: APC mini mk2", "controller gone").

## Output

- **Commands**: `Command::Me(me, MeCommand::Cut | Auto | Cue(id) | Program(id) | Key(k, Arm(id)) | Brightness(b))`,
  `Command::Values(id, ValueCommand::Set | Hue | NextFollow | StorePreset(k) | RecallPreset(k) | Randomize | Reset)`,
  `Command::Show(ShowCommand::Select | ActiveMe | Layer | Beat(Tap) | Controller(view))`.
- **The device's LEDs**: tally (PGM red, PVW green, an armed key blinks), SEL blue, presets that hold something blue,
  TAP on the beat.

## Example: a switcher that only logs what the controller asks for

```rust
use laterna_core::handle;
use laterna_core::snapshot::{MeSnapshot, Snapshot};

let (show, owner) = handle::pair();
// what the controller shows: one ME "LED", no scenes (a switcher publishes the whole show, every frame)
owner.publish(Snapshot { mes: vec![MeSnapshot { name: "LED".into(), ..Default::default() }], ..Default::default() });
let _apc = laterna_control_apc::start(show, |s| println!("{}", s));
for _ in 0..100 {
    for c in owner.commands() {
        println!("{:?}", c); // e.g. Me(MeId(0), Cut)
    }
    std::thread::sleep(std::time::Duration::from_millis(50));
}
```

On Linux midir needs ALSA (`libasound2-dev`).
