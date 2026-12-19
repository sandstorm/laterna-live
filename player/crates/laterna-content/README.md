# laterna-content

**What every kind of content (cables patch, ISF shader, Shadertoy) looks like to the switcher: the `Content` trait.**

Content: this crate is only the interface. Each kind implements it in its own crate (`laterna-content-cables`,
`laterna-content-isf`, `laterna-content-shadertoy`); the switcher and `laterna-render` hold a `Box<dyn Content>` and
know nothing else about it. It has no GL dependency.

## Content, briefly

A **content** is something that draws a picture for a given time. The one who drives it asks for frame after frame,
each with its time in seconds since the start, and says where to draw: a GL framebuffer, passed as its number (a
`u32` name in the GL context that is current on the calling thread, see `laterna-base-gl`).

```
time:     0.00     0.02     0.04     0.06   … seconds (50 frames per second)
          │        │        │        │
frame():  ▣        ▣        ▣        ▣      each call draws one picture into the framebuffer `fbo`
```

Besides that, a content has **controls** (`Param`): a name, a kind and a default. Their values are JSON:

```rust
use laterna_content::{Param, ParamKind};
use serde_json::json;

let speed = Param {
    name: "speed".into(),
    label: "Speed".into(),
    kind: ParamKind::Float { min: Some(0.0), max: Some(4.0) }, // a slider from 0 to 4
    default: json!(1.0),
};
let value = json!(2.5); // what the operator set
```

In the switcher, each source runs on a thread of its own (`player/src/live/source_thread.rs`): it opens the file as
a `Box<dyn Content>`, calls `set_live()`, then `frame(time, fbo)` once per frame. The SEL strip and the web page show
`params()` and send values back through `set_param`.

## Core Idea

```
            ┌─────────────────────── Box<dyn Content> ───────────────────────┐
 time, fbo ─┼─► frame(time, fbo) ──────────────────────────► a picture in fbo │
 name, JSON ┼─► set_param(name, &value)   (from the next frame on)            │
            │   params() ──────────────────────────────────► Vec<Param> ──────┼─► SEL strip, web page (Param::to_json)
            │   number("outSeconds") ──────────────────────► Option<f64> ─────┼─► how long a key's out animation runs
            │   take_log(), note() ────────────────────────► lines for the log┼─► the switcher's log
            └────────────────────────────────────────────────────────────────┘
```

Only `frame` is required; every other method has a default that does nothing.

## Input: what the driver calls

With the content's GL context current on the calling thread:

```rust
fn drive(content: &mut dyn laterna_content::Content, fbo: u32) {
    content.set_live();                                  // once, after loading: never hold up the show
    content.set_param("speed", &serde_json::json!(2.5)); // whenever the operator moves a control
    for k in 0..3 {
        content.frame(k as f64 / 50.0, fbo);             // 50 frames per second, into fbo
    }
}
```

The JSON of a value, by `ParamKind`: `Float` a number, `Bool` a bool, `Choice` one of its `values`, `Color`
`[r, g, b, a]` (0..1), `Point` `[x, y]`, `Text` a string, `Event` `true` for one frame, `Image` a file name in the
content's folder or `"show:<path>"`.

## Output: what comes back

```rust
fn report(content: &mut dyn laterna_content::Content) {
    for p in content.params() {
        println!("{}", p.to_json()); // {"default":1.0,"kind":"float","label":"Speed","max":4.0,"min":0.0,"name":"speed"}
    }
    let out = content.number("outSeconds"); // Some(1.5): a cables patch's number variable
    for line in content.take_log() {        // what went wrong since the last call
        eprintln!("{line}");
    }
    if let Some(n) = content.note() {       // "unsupported: …": what it can't do
        eprintln!("{n}");
    }
}
```

## Example: a content of your own

```rust
use laterna_content::{Content, Param, ParamKind};
use serde_json::{json, Value as Json};

/// One colour over the whole frame, pulsing at `speed` times a second.
struct Pulse {
    speed: f64,
}

impl Content for Pulse {
    fn frame(&mut self, time: f64, fbo: u32) {
        let level = 0.5 + 0.5 * (time * self.speed * std::f64::consts::TAU).sin();
        // with laterna-base-gl: bind `fbo`, ClearColor(level, 0, 0, 1), Clear(COLOR_BUFFER_BIT)
        let _ = (level, fbo);
    }
    fn params(&self) -> Vec<Param> {
        vec![Param { name: "speed".into(), label: "Speed".into(), kind: ParamKind::Float { min: Some(0.0), max: Some(4.0) }, default: json!(1.0) }]
    }
    fn set_param(&mut self, name: &str, v: &Json) {
        if let ("speed", Some(s)) = (name, v.as_f64()) {
            self.speed = s;
        }
    }
}

let mut pulse: Box<dyn Content> = Box::new(Pulse { speed: 1.0 }); // what the switcher holds
drive(pulse.as_mut(), 0);
report(pulse.as_mut());
```
