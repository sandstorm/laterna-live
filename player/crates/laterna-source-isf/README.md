# laterna-source-isf

**ISF shaders as live sources: their inputs become controls, their passes run every frame.**

Source: a `laterna_source::Source`. It loads a `.fs` file (or ISF source text) and draws its frames into a
framebuffer you give it.

## ISF, briefly

A **fragment shader** is a small GLSL program the GPU runs once for every pixel; it answers "what colour is this
pixel?" from the pixel's position, the time and a few values (**uniforms**). **ISF** (Interactive Shader Format, by
Vidvox; used by VDMX, HeavyM, …) is a fragment shader with a JSON header in its first comment. The header
names the **inputs**, which a host shows as controls; the host fills in the uniforms and draws.

```glsl
/*{
  "ISFVSN": "2",
  "INPUTS": [
    {"NAME": "speed", "TYPE": "float", "DEFAULT": 0.4, "MIN": 0.0, "MAX": 2.0},
    {"NAME": "colorA", "TYPE": "color", "DEFAULT": [0.05, 0.1, 0.35, 1.0]}
  ]
}*/
void main() {
  vec2 uv = isf_FragNormCoord;                 // this pixel, 0..1 from bottom left
  float v = 0.5 + 0.5 * sin(uv.x * 10.0 + TIME * speed);
  gl_FragColor = vec4(colorA.rgb * v, 1.0);    // inputs and TIME are plain uniforms
}
```

Input types: `float`, `bool`, `long` (a choice), `color`, `point2D`, `event` (true for one frame), `image` (a file
named after the input next to the shader), `audio` / `audioFFT` (the machine's audio input as an image). Optional
`PASSES` render into buffers first (sized by expressions like `"$WIDTH/2"`, `PERSISTENT` ones keep their picture
from frame to frame). A shader folder holds `<name>.fs` (and optionally `<name>.vs`) and the images it names.

## Core Idea

```
 plasma.fs ──► Isf::load(&ctx, path, env) ──► doc::parse(src) ──► Doc { inputs, passes, imported, body }
                                         glsl::fragment / glsl::vertex ──► one GLES3 program
                                         image files next to it, the audio input if an input wants it

 every frame:  isf.frame(time, fbo) ──► uniforms: TIME, TIMEDELTA, RENDERSIZE, FRAMEINDEX, DATE, the inputs' values
                                    ──► pass 0 … n-1 into their buffers ──► the last pass into `fbo`

 controls:     isf.params() / isf.set_param(name, value)     file_params(path): the same without GL
```

`Isf` implements `laterna_source::Source`.

## Input

```rust
use laterna_base_gl::OffscreenGlContext;
use laterna_source::{Env, ParamValue, Source};
use laterna_source_isf::Isf;
use std::path::Path;

// a GL context, current on this thread; the shader renders at its size
let ctx = OffscreenGlContext::new(640, 360)?;
let mut isf = Isf::load(&ctx, Path::new("plasma.fs"), Env::live(1))?;
// or from text; image files resolve against the folder given
let mut inline = Isf::from_source(&ctx, "/*{\"ISFVSN\": \"2\"}*/\nvoid main() { gl_FragColor = vec4(1.0); }", None, Path::new("."), Env::render(Env::PROTOCOL_SEED))?;
// a control, from the next frame on: a number, a bool, [x, y], [r, g, b, a]; an event fires with true
isf.set_param("speed", &ParamValue::Float(1.5));
// once per output frame: seconds since the start (TIME), the framebuffer to draw into
isf.frame(0.5, ctx.fbo);
```

## Output

```rust
// what the shader drew: in `fbo`; e.g. read back as RGBA, top row first
let rgba: Vec<u8> = ctx.read_rgba_from(ctx.fbo);
// the controls: every input but images and audio (float: a slider MIN..MAX, long: a choice, …)
for p in isf.params() {
    println!("{} ({:?}) default {}", p.label, p.kind, p.default);
}
// the same from the file, without GL (no context needed, e.g. to list a folder of shaders)
let controls = laterna_source_isf::file_params(Path::new("plasma.fs"))?;
let log: Vec<String> = isf.take_log(); // images that did not load, buffers that fell back to 8 bit
let note: Option<String> = isf.note(); // "no audio input: audio inputs are silent"
```

## Example: a control moving over time

```rust
use laterna_base_gl::OffscreenGlContext;
use laterna_base_media::png;
use laterna_source::{Env, ParamValue, Source};
use laterna_source_isf::Isf;
use std::path::Path;

let ctx = OffscreenGlContext::new(640, 360)?;
let mut plasma = Isf::load(&ctx, Path::new("plasma.fs"), Env::live(1))?;
plasma.set_param("colorB", &ParamValue::Color([1.0, 0.8, 0.0, 1.0])); // a color input: [r, g, b, a]
plasma.set_param("bands", &ParamValue::Float(3.0)); // a long input: one of its VALUES
for k in 0..120 {
    let t = k as f64 / 60.0; // two seconds at 60 fps
    plasma.set_param("scale", &ParamValue::Float(3.0 + 6.0 * t / 2.0)); // zooms out from 3 to 9
    plasma.frame(t, ctx.fbo);
}
let rgba = ctx.read_rgba_from(ctx.fbo); // the last frame
std::fs::write("plasma.png", png::encode_rgba(640, 360, &rgba)).map_err(|e| e.to_string())?;
```

ISF 1 files (`PERSISTENT_BUFFERS`, `vv_FragNormCoord`) read the same way. `doc::parse` and `glsl::fragment` give the
parsed header and the GLES3 source without drawing.
