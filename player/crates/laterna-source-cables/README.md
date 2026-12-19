# laterna-source-cables

**cables.gl patches, run in Rust without a JavaScript engine.**

Source: a `laterna_source::Source`. It loads a `patch.json` and draws its frames into a framebuffer you give it.

## cables patches, briefly

[cables.gl](https://cables.gl) is a visual programming tool that runs in the browser. A **patch** is a graph of
**ops** (boxes) whose **ports** are wired together by **links**. Two kinds of things flow along the links:
**triggers** ("run now", e.g. once per frame) and **values** (numbers, strings, textures, arrays).

```
 [Ops.Gl.MainLoop_v2] ── trigger ──► render [Ops.Gl.ClearColor] ── trigger ──► exe [Ops.Trigger.Sequence] ──► …
   fires once per frame                  clears the screen to r g b a
```

The editor saves the patch as JSON: each op has its name with version (`objName`), an id, its input values and its
links. A shortened excerpt:

```json
{ "ops": [
  { "objName": "Ops.Gl.MainLoop_v2", "id": "op1" },
  { "objName": "Ops.Gl.ClearColor", "id": "op2",
    "portsIn": [ { "name": "r", "value": 0.08 },
                 { "name": "render", "links": [ { "objOut": "op1", "portOut": "trigger", "objIn": "op2", "portIn": "render" } ] } ] },
  { "objName": "Ops.Vars.VarSetNumber_v2", "id": "op4",
    "portsIn": [ { "name": "Value", "value": 120 }, { "name": "Variable", "value": "bpm" } ],
    "uiAttribs": { "title": "bpm  range 60 180" } }
] }
```

Every op here is a 1:1 Rust port of cables' JS op: the same ports in the same order, the same defaults, the same
results. `ops::registry()` maps each `objName` to its port.

## Core Idea

```
 patch.json ──► Patch::load(&ctx, path, assets, base, env) ──► Patch { engine: Engine }   + LoadReport { unsupported, warnings }
                  ops::registry(): objName → constructor        (ops: Vec<OpSlot>, ports: Vec<Port>)

 every frame:  patch.frame(time, fbo) ──► Engine::frame(base + time)
                                            ├─ before_frame   (setTimeout-style timers)
                                            ├─ anim_frame     (keyframes, timeline time)
                                            └─ MainLoop triggers ─► ops draw through cgl ─► pixels in `fbo`

 controls:      patch.params() / set_param(name, value)  variables, shader uniforms, image files as controls
                patch.number("outSeconds")                number variables the patch publishes
```

`Patch` implements `laterna_source::Source`; frames, controls, published numbers and the log all go through it.

## Input

```rust
use laterna_base_gl::OffscreenGlContext;
use laterna_source::{Env, ParamValue, Source};
use laterna_source_cables::Patch;

// a GL context, current on this thread; the patch renders at its size
let ctx = OffscreenGlContext::new(640, 360)?;
// assets (textures, fonts, …) resolve against the patch's folder (or Some(dir)); the engine clock starts at 10 s
let (mut patch, report) = Patch::load(&ctx, "patch.json", None, 10.0, Env::render(Env::PROTOCOL_SEED))?;
// once per output frame: seconds since the start, and the framebuffer to draw into
patch.frame(1.0 / 60.0, ctx.fbo);
// a control, from the next frame on (JSON: number, bool, [x, y], [r, g, b, a], string)
patch.set_param("bpm", &ParamValue::Float(128.0));
```

## Output

```rust
// what the patch drew: in `fbo` (GL rows bottom-up); e.g. read back as RGBA, top row first
let rgba: Vec<u8> = ctx.read_rgba_from(ctx.fbo);
// what was not loaded: ops not ported yet ("Ops.Foo.Bar_v2"), problems while loading
println!("unsupported {:?}, warnings {:?}", report.unsupported, report.warnings);
// the controls: patch variables (an op title "bpm  range 60 180" gives a slider 60..180), unlinked shader uniforms
// ("shader/<name>"), image files of texture ops ("port/<op id>/File")
for p in patch.params() {
    println!("{} ({}) = {}", p.label, p.name, p.default);
}
let out: Option<f64> = patch.number("outSeconds"); // a number variable the patch sets
let log: Vec<String> = patch.take_log(); // log lines since the last call (errors of ops, files not found, …)
```

## Example: a patch as PNG frames

```rust
use laterna_base_gl::OffscreenGlContext;
use laterna_base_media::png;
use laterna_source::{Env, ParamValue, Source};
use laterna_source_cables::Patch;

let ctx = OffscreenGlContext::new(640, 360)?;
let (mut patch, report) = Patch::load(&ctx, "patch.json", None, 10.0, Env::render(Env::PROTOCOL_SEED))?;
if !report.unsupported.is_empty() {
    eprintln!("not ported yet: {}", report.unsupported.join(", ")); // those ops do nothing
}
patch.set_param("bpm", &ParamValue::Float(140.0)); // the variable "bpm" of the excerpt above
for k in 1..=60 {
    patch.frame(k as f64 / 60.0, ctx.fbo); // one second at 60 fps
    if k % 30 == 0 {
        let rgba = ctx.read_rgba_from(ctx.fbo);
        std::fs::write(format!("frame_{k:04}.png"), png::encode_rgba(640, 360, &rgba)).map_err(|e| e.to_string())?;
    }
}
```

## An op

An op is a struct that implements `engine::Op`, plus a constructor that creates its ports through `engine::Builder`
in the JS op's order and with its names and defaults. Hooks are `changed` (onChange), `triggered` (onTriggered),
`anim_frame` (onAnimFrame), `patch_loaded`, … The ops live in `src/ops/`, a folder per cables namespace with a file
per op (`Ops.Math.Compare.Equals` is `src/ops/math/compare/equals.rs`); the folder's `mod.rs` registers them in its
`register` fn.

```rust
use laterna_source_cables::engine::{Builder, Engine, Op, PortId};

struct Double { input: PortId, out: PortId }

impl Op for Double {
    fn changed(&mut self, e: &mut Engine, _port: PortId) {
        let v = e.num(self.input) * 2.0; // read an input port
        e.set_num(self.out, v); // set an output: linked inputs see it (and run `changed`)
    }
}

fn double(b: &mut Builder) -> Box<dyn Op> {
    Box::new(Double { input: b.in_float("Number", 0.0), out: b.out_number("Result") })
}
// in src/ops/math/double.rs; src/ops/math/mod.rs declares it and, in register(r: &mut Registry): r.insert("Ops.Math.Double", double);
```

Porting an op: read the JS, create its ports in the same order with the same names and defaults, copy its shaders
into `shaders/`, register it. Feature `video` (default) plays video files with the system's
FFmpeg. The shaders under `shaders/` are cables' own (MIT).
