# laterna-show-types

**What every part of a show names things by and measures them in.**

Values only: no rules, no state, nothing that runs. A timeline, the mixer and the Web UI all speak of a scene, an ME or a
control; here is what they say.

## A show, briefly

A show has **scenes** (a folder each, with a patch or a shader) and **MEs** (mix effects, as on a vision mixer: each mixes
scenes to a picture of its own). On an ME a scene is the **program** (on air), the **preview** (next), or lies over the
program on a **DSK** (a downstream key: a logo, a name). A scene has **controls** (a speed, a colour, a text); a **preset**
keeps how they are set, a **bank** is a page of the grid of scenes.

## Core Idea

Two texts are easily mixed up, a scene's id and an ME's name are not:

```text
 ids       SceneId "led/01-red"   MeId 0 (its place)   MeName "LED"   DskId   BankId   PresetSlot   ControlName "speed"
 time      ShowSeconds            a moment on the show clock (how long something takes is a plain f64)
 controls  Values                 ControlName ──► ParamValue      what each control is set to
           Animations             ControlName ──► Animation       what moves it: the beat, the sound
           Preset                 both, kept in a slot
 colour    ColorWheel, Harmony    a scene's colours connected, so that one turns all
 hue       pos, moved             a colour on one fader
 palette   Palette                the colours an ME keeps from scene to scene, by what they are for (ColorRole)
 sound     ChannelOutputs         per channel of a file, the sound outputs it is heard on
 chance    chance(name, n)        the n-th random number of a name, the same wherever it is drawn
```

## Input

Made from what a file, a page or a source says; from there on the type goes through every layer.

```rust
use laterna_show_types::ids::{ControlName, MeId, SceneId};
use laterna_show_types::time::ShowSeconds;

let scene = SceneId("led/01-red".into());
let speed = ControlName("speed".into());
let (led, taken) = (MeId(0), ShowSeconds(12.0));
```

## Output

The plain value at the edges: as text, as JSON, as a number.

```rust
use laterna_show_types::ids::{DskId, SceneId};
use laterna_show_types::time::ShowSeconds;

assert_eq!(serde_json::to_string(&SceneId("led/01-red".into())).unwrap(), "\"led/01-red\"");
assert_eq!(DskId(0).index(), 0);
let taken = ShowSeconds(12.0);
assert_eq!((taken + 2.5) - taken, 2.5); // a moment and seconds make a moment, two moments the seconds between them
```

With the feature `ts` the types with JSON have TypeScript bindings (ts-rs), as laterna-core's.

## Example

What a scene's controls are set to, and what moves one of them:

```rust
use laterna_show_types::controls::{Animation, Animations, Curve, Ends, Signal, Values};
use laterna_show_types::ids::ControlName;
use laterna_source::ParamValue;

let mut values = Values::new();
values.insert(ControlName("title".into()), ParamValue::Text("Hello".into()));

let mut animations = Animations::new();
let up_and_down = Signal::Beat { curve: Curve::Sine, beats: 4.0 };
animations.insert(ControlName("size".into()), Animation { signal: up_and_down, ends: Ends::Numbers(0.2, 1.0), soft: false });

assert_eq!(animations["size"].mode(), "beat");
assert_eq!(values["title"].as_str(), Some("Hello"));
```
