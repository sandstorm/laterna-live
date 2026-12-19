# laterna-content-isf

ISF (Interactive Shader Format, Vidvox; used by VDMX, HeavyM) shaders as Laterna Live content. Also the runtime
for `laterna-content-shadertoy`.

## What it hides

- Reading the JSON header in the shader's first comment: inputs, passes, imported images, ISF 1 and 2 (`doc`).
- Turning desktop GLSL (`gl_FragColor`, `texture2D`, `IMG_*` macros) into GLSL ES 3.00 with a prelude of the ISF
  uniforms (`glsl`).
- Passes with targets, persistent and float buffers sized by expressions, image inputs loaded from files next to
  the shader, audio / audioFFT from the machine's audio input, TIME, TIMEDELTA, RENDERSIZE, PASSINDEX, FRAMEINDEX, DATE.

## Public interface

- **`Isf::load(&ctx, fs_path)`**: loads `<name>.fs` (and `<name>.vs` if present) for a laterna-base-gl
  `OffscreenGlContext` current on this thread, rendering at its size.
- **`Isf::from_source(&ctx, src, vs, dir)`**: the same from text; images resolve against `dir`.
- **`Isf` implements `Content`**: `frame(time, fbo)`, `params()` (inputs other than images and audio, as controls:
  event, bool, long as choice, float, point2D, color), `set_param(name, json)`.
- **`file_params(fs_path)`**: the controls of a shader file without GL. `params(&Doc)` the same for a parsed document.
- **`doc::parse(src) -> Doc`**: the header and GLSL body; `doc::eval` evaluates a pass size expression.
- **`glsl::fragment` / `glsl::vertex`**: the GLES3 source for a document.

```rust
use laterna_base_gl::OffscreenGlContext;
use laterna_content::Content;

let ctx = OffscreenGlContext::new(640, 360)?;
let mut s = laterna_content_isf::Isf::load(&ctx, std::path::Path::new("shaders/plasma/plasma.fs"))?;
s.set_param("speed", &serde_json::json!(0.5));
s.frame(1.0, ctx.fbo);
```
