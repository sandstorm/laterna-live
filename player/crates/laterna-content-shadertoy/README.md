# laterna-content-shadertoy

**Shadertoy code as live content, pasted as it is.**

Content: something the switcher shows. It wraps Shadertoy code into an ISF shader and lets `laterna-content-isf`
run it.

## Shadertoy, briefly

[Shadertoy](https://www.shadertoy.com) is a website of fragment shaders: small GLSL programs the GPU runs once for
every pixel. Its **Image** tab holds a function `mainImage` that gets the pixel's position in pixels (`fragCoord`)
and writes its colour (`fragColor`). The site provides the uniforms: `iTime` (seconds), `iResolution` (the size),
`iFrame`, and up to four inputs `iChannel0` … `iChannel3` (pictures, other buffers, sound, …).

```glsl
// tutorial/show/16-shaders/st-rings/image.glsl
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = (fragCoord - 0.5 * iResolution.xy) / iResolution.y; // the centre is 0, the height -0.5..0.5
    float r = length(uv);
    float rings = 0.5 + 0.5 * cos(r * 30.0 - iTime * 3.0);         // rings moving outwards
    fragColor = vec4(mix(vec3(0.02, 0.03, 0.08), vec3(0.3, 0.8, 1.0), rings * smoothstep(0.8, 0.0, r)), 1.0);
}
```

In the switcher, a scene folder of a show holds `image.glsl` (the Image tab, pasted) and optionally the pictures for
the channels: `iChannel0.png` … `iChannel3.png` (or .jpg / .webp).

## Core Idea

```
 image.glsl ──► to_isf(code) ──► an ISF document (String):
                                   header: four image inputs iChannel0 … iChannel3
                                   #define iTime TIME, iResolution vec3(RENDERSIZE, 1.0), iFrame FRAMEINDEX, …
                                   your code, then main() { mainImage(c, gl_FragCoord.xy); gl_FragColor = c (opaque) }
            ──► Isf::from_source(&ctx, isf, None, folder) ──► laterna_content_isf::Isf  (a Content)
```

`load` does both steps. Supported: iResolution, iTime, iTimeDelta, iFrame, iFrameRate, iDate, iChannel0-3,
iChannelResolution, iChannelTime; iMouse is always 0. One pass: no Buffer A-D, no Common tab, no sound channels.

## Input

```rust
use laterna_base_gl::OffscreenGlContext;
use laterna_content::Content;
use std::path::Path;

// a GL context, current on this thread; the shader renders at its size
let ctx = OffscreenGlContext::new(640, 360)?;
// iChannel0.png … resolve against the file's folder; a missing channel is black
let mut rings = laterna_content_shadertoy::load(&ctx, Path::new("tutorial/show/16-shaders/st-rings/image.glsl"))?;
// once per output frame: seconds since the start (iTime), the framebuffer to draw into
rings.frame(2.0, ctx.fbo);
```

## Output

```rust
// what the shader drew: in `fbo`; e.g. read back as RGBA, top row first
let rgba: Vec<u8> = ctx.read_rgba_from(ctx.fbo);
// no controls: Shadertoy code has no inputs (the channels are files, not controls)
assert!(rings.params().is_empty());
// the ISF document, without GL (to look at, or to save as a .fs)
let isf: String = laterna_content_shadertoy::to_isf("void mainImage(out vec4 c, in vec2 p) { c = vec4(1.0); }");
```

## Example: code from the clipboard, frame by frame

```rust
use laterna_base_gl::OffscreenGlContext;
use laterna_content::Content;
use laterna_content_isf::Isf;
use std::path::Path;

let code = r#"
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    fragColor = vec4(fragCoord / iResolution.xy, 0.5 + 0.5 * sin(iTime), 1.0);
}"#;
let ctx = OffscreenGlContext::new(320, 180)?;
// the same as load(), from text: no channel pictures (the folder "." has none)
let mut s = Isf::from_source(&ctx, &laterna_content_shadertoy::to_isf(code), None, Path::new("."))?;
for k in 0..60 {
    s.frame(k as f64 / 60.0, ctx.fbo); // one second: the blue goes up and back
}
let rgba = ctx.read_rgba_from(ctx.fbo);
println!("top left pixel {:?}", &rgba[..4]); // red 0, green near 255 (top row), blue from sin(1 s)
```

A compile error names the line in your code (the wrapper sets `#line 1` before it).
