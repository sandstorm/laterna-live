# laterna-control-speed-editor

**The Blackmagic DaVinci Resolve Speed Editor as the Timelines editor's keyboard: its keys and wheel go to the page, its lights come from it.**

An adapter: it tells the show only through laterna-core's `InternalCommand::SpeedEditor` and reads it only from its `Snapshot`. The
show does nothing with the keys; the page that has the Timelines screen open edits with them (web-ui `extensions/speed-editor`).

## The device, briefly

The Speed Editor is a HID device, over USB or Bluetooth (vendor 0x1edb, product 0xda0e; over Bluetooth also found by its name): 43 keys, a jog wheel, 21 lights. It sends nothing until the
computer has answered its challenge (a login over feature report 6, which holds for about ten minutes). Then it reports:

```
keys held (report 4):  [0x04, 0x0f,0x00, 0x09,0x00, 0,0, 0,0, 0,0, 0,0]   CUT and TRIM IN held (six LE16 key codes, 0: none)
the wheel (report 3):  [0x03, 0x00, 0x68,0x01,0x00,0x00, 0x00]            mode 0 (relative): one step on (360 units, LE32, signed)
                       [0x03, 0x03, 0x00,0x08,0x00,0x00, 0x00]            mode 3 (absolute): 2048 from where it stood, 45°
the wheel's mode (report 3, sent): [0x03, mode, 0,0,0,0, 0xff]            0: steps, 3: where it stands (from 0 there now)
lights (report 2, sent):     [0x02, bits LE32]                            CUT, DIS, SNAP, CAM 1–9, …
wheel lights (report 4, sent): [0x04, bits]                               JOG, SHTL, SCRL
```

What is known about it was found by Sylvain Munaut (bmd.py in <https://github.com/smunaut/blackmagic-misc>); `src/auth.rs`
ports the login's maths from there.

```rust
use laterna_control_speed_editor::report::{self, Report};
use laterna_core::api::speed_editor::SpeedEditorKey::*;

assert_eq!(report::parse(&[4, 0x0f, 0, 0x09, 0, 0, 0, 0, 0, 0, 0, 0, 0]), Some(Report::Keys(vec![Cut, TrimIn])));
assert_eq!(report::lights(&[Cut, Shuttle])[1], [4, 0b10]);
```

## Core Idea

```
  USB / Bluetooth HID ──► device.rs (login, read) ──► report.rs: Report ──► SpeedEditorInput (held, presses counted, wheel summed)
                                                                    └─► InternalCommand::SpeedEditor (when it changed)
  every 15 ms:  Snapshot::speed_editor.lights (the page's) ──► report.rs: lights ──► device.rs (when they changed)
                Snapshot::speed_editor.wheel ──► report.rs: wheel_mode ──► device.rs (when it changed; SHTL: absolute)
```

What goes to the show is a state, not events: how often each key went down, the keys held, the wheel's steps summed up, and in
the absolute mode where the wheel stands (`shuttle`, ±4096 a quarter turn). A page that misses a
snapshot still counts every press. The page with the Timelines screen says which keys light and how the wheel reports (`ShowCommand::SpeedEditorLights`,
again and again while it is open); the last page that took the Speed Editor holds it (`SpeedEditorHolder` in laterna-core).

The device is looked for every 2 s while it is not there (listing the HID devices opens none), opened once and kept until it is
unplugged; it logs in again a minute before its login runs out.

## Input

```rust
let (handle, inbox) = laterna_core::api::handle::pair(); // or a running show's SwitcherHandle
let speed_editor = laterna_control_speed_editor::start(handle);
// … the show runs …
drop(speed_editor); // stops, the lights go out
```

## Output

```rust
use laterna_core::api::command::{Inbound, InternalCommand};

for c in inbox.commands() {
    if let Inbound::Internal(InternalCommand::SpeedEditor(input)) = c {
        // input.device: Some("DaVinci Resolve Speed Editor"); input.held: [Cut]; input.presses: {cut: 3}; input.jog: -1440
    }
}
```

## On the machine

- macOS: no driver; DaVinci Resolve must not run at the same time (it takes the device).
- Bluetooth: pair it in the system settings first. With a cable and Bluetooth at once it uses the cable. Over Bluetooth its battery goes to the page (the chip in the top bar, red below 15 %).
- Linux: the user needs access to the hidraw device (a udev rule for 1edb:da0e).
