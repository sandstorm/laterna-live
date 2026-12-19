# laterna-base-gl

OpenGL ES 3 through EGL, loaded at run time with `dlopen`: no build-time GL dependency. Every
other crate that draws (content, mixer, outputs) gets its GL from here. It is the only place with EGL `unsafe`.

## What it hides

- Finding and loading the libraries: `$LATERNA_EGL` / `$LATERNA_GLES`, then the binary's folder (also `..` for
  `cargo test` binaries and examples, `../Frameworks` for an app bundle), then the system path. macOS: ANGLE's
  `libEGL.dylib` / `libGLESv2.dylib` (Metal backend; `mise run laterna:build` copies them next to the binary). Linux:
  Mesa's `libEGL.so.1` / `libGLESv2.so.2`; headless contexts use the surfaceless platform (no X server).
- EGL configs, share groups, window surfaces (macOS `CALayer`, X11 window id), swap intervals.
- GL turns: with `SERIALIZE` set (drivers that break when contexts of one share group run on several threads at
  once), each thread renders in turn behind a fair ticket lock.
- Packing frames into what output cards take (BGRA, 8-bit YUV 4:2:2 "2vuy", key as grey) on the GPU, with an
  asynchronous readback that never stalls.

## Public interface

- **`OffscreenGlContext::new(w, h)`**: a GLES 3 context, current on this thread, with an offscreen RGBA8 + depth framebuffer
  `fbo`. Fields `gl`, `width`, `height`, `fbo`. `read_rgba()` / `read_rgba_from(fbo)`: RGBA bytes, top row first.
- **`Gl`**: the GLES 3 entry points as function pointers, called `unsafe { (g.Clear)(mask) }`; the constants
  (`FRAMEBUFFER`, `TEXTURE_2D`, …) at the crate root. `g.program(vs, fs)` compiles and links; `g.string(RENDERER)`.
- **Threads**: `ctx.share_group()` → `ShareGroup` (`Send`); `OffscreenGlContext::new_shared(&group, w, h)` on another thread shares
  textures (not framebuffers or VAOs). `destroy()` when done.
- **Windows**: `OffscreenGlContext::for_windows(w, h, native_display)`, `create_window_surface(native_window, vsync)`,
  `present(&win, w, h)` (letterboxed), `present_from(&win, …, src, …)`.
- **Turns**: `ctx.turn()` (a guard; `None` when not serialized), `without_turn(|| …)` around anything that blocks
  without GL (files, decoding, channels), `let_others()` inside long GL work.
- **`RenderTarget::new(&g, w, h)`**: a colour texture + depth framebuffer (`fbo`, `texture`); `delete(&g)`.
- **`pack::Packer::new(&g, w, h, Format::Bgra | Format::Yuv422 { rec601 }, key)`**, `push(&g, src_fbo, |bytes, stride| …)`
  hands back the frame from `RING - 1` pushes ago; `pack::Readback` does the same for plain RGBA8.
- **Tests** that make a context take `TEST_LOCK` first (ANGLE breaks when test threads interleave);
  `g.live_objects()` counts programs, buffers and textures, for leak checks.

```rust
use laterna_base_gl::{self as gl, OffscreenGlContext};

let ctx = OffscreenGlContext::new(640, 360)?;
let g = &ctx.gl;
unsafe {
    (g.BindFramebuffer)(gl::FRAMEBUFFER, ctx.fbo);
    (g.ClearColor)(1.0, 0.0, 0.0, 1.0);
    (g.Clear)(gl::COLOR_BUFFER_BIT);
}
let rgba = ctx.read_rgba();
```

GL objects are freed explicitly (`delete(&g)`, `destroy()`), not in `Drop`: a `Drop` cannot know whether its
context is current.

Diagnostics: `laterna-content-cables/examples/gpu-probe.rs` (`mise r gpu:probe`): can this GPU time itself (timer queries vs a fence vs
`glFinish`), and with `--patch` the frame times of a cables patch.
