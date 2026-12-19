# laterna-content-shadertoy

Shadertoy shaders as Laterna Live content. A folder holds `image.glsl` (the Image tab's code as pasted, with
`mainImage(out vec4 fragColor, in vec2 fragCoord)`) and optionally `iChannel0.png` … `iChannel3.png` (or .jpg/.webp).

## What it hides

The code is wrapped into an ISF document: the Shadertoy uniforms become `#define`s over ISF's (`iTime` -> `TIME`,
`iResolution` -> `RENDERSIZE`, …), the channels become image inputs, and a `main()` calls `mainImage`. `laterna-content-isf`
runs it. Supported: iResolution, iTime, iTimeDelta, iFrame, iFrameRate, iDate, iChannel0-3, iChannelResolution,
iChannelTime; iMouse is always 0. One pass only (no Buffer A-D, no Common tab).

## Public interface

- **`load(&ctx, file) -> Isf`**: loads `image.glsl` for a laterna-base-gl `OffscreenGlContext` current on this thread; channel images
  resolve against its folder. The result is a `laterna_content_isf::Isf`, so a `Content`.
- **`to_isf(code) -> String`**: the ISF document for Shadertoy code (no GL).

```rust
use laterna_base_gl::OffscreenGlContext;
use laterna_content::Content;

let ctx = OffscreenGlContext::new(640, 360)?;
let mut s = laterna_content_shadertoy::load(&ctx, std::path::Path::new("shaders/tunnel/image.glsl"))?;
s.frame(1.0, ctx.fbo);
```
