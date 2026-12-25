# laterna-show-mixing

**The rules by which an ME mixes: how a transition, a fade to black and a DSK go on in time, when automix takes, the
commands for all of it, and what is kept of an ME.**

Values in and out: no picture, no GL, no thread, no lock. The time comes in as an argument; whether a scene is loaded is
known to the caller.

## Mixing, briefly

An **ME** (mix effect, as on an ATEM) has a scene on **program** (on air) and one on **preview** (next). A **take** swaps
the two: at once (CUT), or after preview was dissolved over program (AUTO, or the transition bar moved by hand). A **DSK**
lies over the program and goes on and off by itself, or **tied** with the next take. **FTB** fades everything to black.
**Automix** cues and takes by itself, on the beat.

```text
 seconds       0         0.5         1.0
 AUTO (1 s)    ┃ preview mixed in ▁▂▃▄▅▆▇█ ┃ the take: program and preview swap
 DSK, tied     off ▁▂▃▄▅▆▇█ on             (with the bar as far as it is moved, with a take at once)
```

## Core Idea

`Transition` and `DskState` are plain values that the ME's thread (laterna-switcher) asks once a frame and puts together
with the pictures. `MeAutomix` is an operator, as a person at the desk is one: it sees what the ME shows and sends it
commands. The ME does not know it:

```text
 MeCommand, DskCommand ──► the ME ──► Transition   step(now, dt) ──► how far preview lies over program; whether the take is due
                             │                     ftb()         ──► how black
                             └──────► DskState     step(now)     ──► level(); whether its scene can go

 what the ME shows, the beat ───────► MeAutomix    step(sees, …) ──► the next MeCommand (Cue, Cut, Auto), or nothing
```

- **The rules say when, the ME does it.** A CUT waits until its scene is loaded: only the ME knows that.
- **An AUTO goes on from the bar**, and the bar rests where a take left it: the next one goes the other way.
- `MeOnAir` is an ME as it was left: program, preview, brightness, the palette it keeps. The show starts with it again.

## Input

The commands, here as JSON:

```rust
use laterna_show_mixing::{BarPosition, MeCommand};

let bar: MeCommand = serde_json::from_str(r#"{"do": "transitionBar", "position": 0.25}"#).unwrap();
assert_eq!(bar, MeCommand::TransitionBar { position: BarPosition::new(0.25) });
```

And how it is set: `TransitionRate`, `Brightness`, `Automix`. They hold only what is valid:

```rust
use laterna_show_mixing::{Brightness, TransitionRate};

assert_eq!(TransitionRate::from_secs(1.0).longer().secs(), 1.25);
assert_eq!(Brightness::new(7.0), Brightness::FULL);
```

## Output

What a DSK does, for the pages and controllers (`DskView`), who ask it what their button sends:

```rust
use laterna_show_mixing::{DskCommand, DskView};

let logo = DskView { on_air: true, level: 1.0, ..Default::default() };
assert_eq!(logo.cut(), DskCommand::Cut { on_air: false });
```

With the feature `ts` the types with JSON have TypeScript bindings (ts-rs).

## Example

An AUTO of two seconds, and a DSK that is tied to its take:

```rust
use std::time::{Duration, Instant};

use laterna_show_mixing::{DskState, Transition, TransitionRate};

let start = Instant::now();
let frame = 0.02; // seconds between two frames
let mut transition = Transition::new(TransitionRate::from_secs(2.0));
let mut logo = DskState::default();
logo.set_tie(true);

transition.start_auto(start, None);
assert_eq!(transition.step(start + Duration::from_secs(1), frame), (0.5, false)); // half of preview over program

let (_, take) = transition.step(start + Duration::from_secs(2), frame);
assert!(take); // now program and preview swap
transition.end_auto();
logo.take(start + Duration::from_secs(2), None);
assert_eq!((logo.on(), logo.level()), (true, 1.0));
```
