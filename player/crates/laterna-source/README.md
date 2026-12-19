# laterna-source

**One interface for anything that draws frames (a cables patch, an ISF shader, Shadertoy): the `Source` trait.**

Source: this crate is only the interface. Each kind of source implements it; whoever plays one holds a
`Box<dyn Source>` and needs nothing else. It has no GL dependency.

## Source, briefly

A **source** is something that draws a picture for a given time. The one who drives it asks for frame after frame,
each with its time in seconds since the start, and says where to draw: a GL framebuffer, passed as its number (a
`u32` name in the GL context that is current on the calling thread, see `laterna-base-gl`).

```
time:     0.00     0.02     0.04     0.06   … seconds (50 frames per second)
          │        │        │        │
frame():  ▣        ▣        ▣        ▣      each call draws one picture into the framebuffer `fbo`
```

Besides that, a source has **controls** (`Param`): a name, a kind and a default. Their values are `ParamValue`s:

```rust
use laterna_source::{Param, ParamKind, ParamValue};

let speed = Param {
    name: "speed".into(),
    label: "Speed".into(),
    kind: ParamKind::Float { min: Some(0.0), max: Some(4.0) }, // a slider from 0 to 4
    default: ParamValue::Float(1.0),
};
let value = ParamValue::Float(2.5); // a value for it
assert!(value.fits(&speed.kind));

// its JSON (a file, a message from a page), parsed once; what is no control value is an error
assert_eq!(ParamValue::from_json(&serde_json::json!([1.0, 0.5, 0.0, 1.0])), Ok(ParamValue::Color([1.0, 0.5, 0.0, 1.0])));
assert!(ParamValue::from_json(&serde_json::json!({"r": 1})).is_err());
```

A source is loaded with an **`Env`**: live (a show: sound inputs open, Date.now() is the wall clock, a frame that
never ends panics instead of blocking) or a render (repeatable: no devices, every clock from the frame time), and
the seed of its Math.random. Each kind's loader takes one:

```rust
use laterna_source::Env;

let show = Env::live(42);                                 // a show, Math.random seeded 42
let render = Env::render(Env::PROTOCOL_SEED);             // a repeatable render: the frame protocol's seed, 1234567
assert!(show.live && !render.live);
```

A driver runs each source on a thread of its own: it opens the file as a `Box<dyn Source>` in its `Env`, then calls
`frame(time, fbo)` once per frame. It shows `params()` as controls and sends their values back through `set_param`.

## Core Idea

```
            ┌─────────────────────── Box<dyn Source> ────────────────────────┐
 time, fbo ─┼─► frame(time, fbo) ──────────────────────────► a picture in fbo │
 name, value ┼► set_param(name, &ParamValue) (from the next frame on)         │
 level      ┼─► set_audio_level(level)    (how loud it hears the sound)       │
            │   params() ──────────────────────────────────► Vec<Param> ──────┼─► controls to show (Param::to_json)
            │   number("outSeconds") ──────────────────────► Option<f64> ─────┼─► a number the source publishes
            │   take_log(), note() ────────────────────────► lines for the log┼─► your log
            └────────────────────────────────────────────────────────────────┘
```

Only `frame` is required; every other method has a default that does nothing.

## Input: what the driver calls

With the source's GL context current on the calling thread:

```rust
fn drive(source: &mut dyn laterna_source::Source, fbo: u32) {
    source.set_audio_level(0.5);                        // it hears the sound inputs at half their level
    source.set_param("speed", &laterna_source::ParamValue::Float(2.5)); // whenever a control's value changes
    for k in 0..3 {
        source.frame(k as f64 / 50.0, fbo);             // 50 frames per second, into fbo
    }
}
```

The value, by `ParamKind` (`ParamValue::fits`): `Float` a `Float`, `Choice` the `Float` of one of its `values`,
`Bool` a `Bool`, `Event` `Bool(true)` for one frame, `Color` a `Color` `[r, g, b, a]` (0..1), `Point` a `Point`
`[x, y]`, `Text` a `Text`, `Image` a `Text`: a file name in the source's folder or `"show:<path>"`. As JSON: a number,
true / false, `[r, g, b, a]`, `[x, y]`, a string.

## Output: what comes back

```rust
fn report(source: &mut dyn laterna_source::Source) {
    for p in source.params() {
        println!("{}", p.to_json()); // {"default":1.0,"kind":"float","label":"Speed","max":4.0,"min":0.0,"name":"speed"}
    }
    let out = source.number("outSeconds"); // Some(1.5): a cables patch's number variable
    for line in source.take_log() {        // what went wrong since the last call
        eprintln!("{line}");
    }
    if let Some(n) = source.note() {       // "unsupported: …": what it can't do
        eprintln!("{n}");
    }
}
```

## Example: a source of your own

```rust
use laterna_source::{Source, Param, ParamKind, ParamValue};

/// One colour over the whole frame, pulsing at `speed` times a second.
struct Pulse {
    speed: f64,
}

impl Source for Pulse {
    fn frame(&mut self, time: f64, fbo: u32) {
        let level = 0.5 + 0.5 * (time * self.speed * std::f64::consts::TAU).sin();
        // with laterna-base-gl: bind `fbo`, ClearColor(level, 0, 0, 1), Clear(COLOR_BUFFER_BIT)
        let _ = (level, fbo);
    }
    fn params(&self) -> Vec<Param> {
        vec![Param { name: "speed".into(), label: "Speed".into(), kind: ParamKind::Float { min: Some(0.0), max: Some(4.0) }, default: ParamValue::Float(1.0) }]
    }
    fn set_param(&mut self, name: &str, v: &ParamValue) {
        if let ("speed", ParamValue::Float(s)) = (name, v) {
            self.speed = *s;
        }
    }
}

let mut pulse: Box<dyn Source> = Box::new(Pulse { speed: 1.0 }); // what a driver holds
drive(pulse.as_mut(), 0);
report(pulse.as_mut());
```

Feature `ts`: `ts_rs::TS` on `Param` and `ParamValue`, for TypeScript types of their JSON.
