# laterna-core

The base that every part of Laterna Live builds on. The content crates (`laterna-cables`, `laterna-isf`,
`laterna-shadertoy`) and the `laterna` binary use it for:

| module    | what it gives you                                                                             |
|-----------|-----------------------------------------------------------------------------------------------|
| `gl`      | OpenGL ES 3 through EGL, loaded at run time (`dlopen`): contexts, offscreen framebuffers, windows |
| `content` | the `Content` trait: what a live source (a patch, a shader) implements so the player can drive it |
| `image`   | PNG / JPEG / WebP decoding to RGBA8, ICC profiles converted to sRGB like Chrome                 |
| `png`     | PNG encoding of RGBA frames                                                                   |
| `audio`   | live audio input (cpal), shared per device, and Chrome's AnalyserNode maths (FFT bytes)       |
| `video`   | video file decoding with FFmpeg on a thread of its own (feature `video`)                      |
| `mixer`   | GPU blending of rendered pictures: cross-dissolve, keys over a picture, dimming, upscaling      |
| `pack`    | GPU packing of frames into what output cards take (BGRA, YUV 4:2:2, key) + async readback       |

It has no build-time GL dependency and no JavaScript engine. It only depends on crates for decoding, audio and (optionally)
FFmpeg.

## Using it

```toml
[dependencies]
laterna-core = { path = "crates/laterna-core" }                            # with video (needs FFmpeg)
# laterna-core = { path = "crates/laterna-core", default-features = false } # without video
```

Feature `video` (default) links the system FFmpeg (`brew install ffmpeg`, or the `libav*-dev` packages on Linux).

At run time it needs an EGL + GLES 3 implementation:

- **Linux**: Mesa's `libEGL.so.1` / `libGLESv2.so.2`. Headless contexts use the surfaceless platform, so no X server is needed.
- **macOS**: ANGLE's `libEGL.dylib` / `libGLESv2.dylib` (Metal backend). `mise run player:build` copies them from
  `.deps/angle` next to the binary.

The libraries are searched in this order: `$LATERNA_EGL` / `$LATERNA_GLES`, then the binary's folder (also `..`, for
`cargo test` binaries, and `../Frameworks`, for an app bundle), then the system library path.

### Rendering a frame offscreen

```rust
use laterna_core::content::Content;
use laterna_core::gl::{self, GLuint, Gl, Headless};

/// A content that pulses red over time.
struct Pulse {
    gl: Gl,
}

impl Content for Pulse {
    fn frame(&mut self, time: f64, fbo: GLuint) {
        let g = &self.gl;
        unsafe {
            (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
            (g.ClearColor)((time.sin() * 0.5 + 0.5) as f32, 0.0, 0.0, 1.0);
            (g.Clear)(gl::COLOR_BUFFER_BIT);
        }
    }
}

fn main() -> Result<(), String> {
    let ctx = Headless::new(640, 360)?; // a GLES 3 context, current on this thread, with a 640x360 RGBA8 + depth fbo
    let mut c = Pulse { gl: ctx.gl };
    c.frame(1.0, ctx.fbo);
    let rgba = ctx.read_rgba(); // top row first
    std::fs::write("frame.png", laterna_core::png::encode_rgba(640, 360, &rgba)).map_err(|e| e.to_string())
}
```

Real contents are made by their crates, each from a `&Headless` (for example `laterna_isf::Isf::load(&ctx, path)`).
The binary then drives them only through `Box<dyn Content>`.

## Main APIs

### `gl`: contexts and GL calls

- **`Headless::new(w, h)`**: creates a GLES 3 context, makes it current on the calling thread, and gives it an offscreen
  RGBA8 + depth/stencil framebuffer `fbo` of `w`×`h`. Fields: `gl`, `width`, `height`, `fbo`.
- **`Gl`**: the GL ES 3 entry points as function pointers (`Copy`), called as `unsafe { (g.Clear)(mask) }`. The
  `gl::` constants (`FRAMEBUFFER`, `TEXTURE_2D`, `RGBA8`, …) cover what the engine uses. Helpers:
  `g.program(vs, fs) -> Result<GLuint, String>` (compile + link, `Err` is the driver's log) and `g.string(gl::RENDERER)`.
  If you need a function that `Gl` does not have, use `ctx.proc_address("glFoo")`. Add it to the `gl_api!` list in
  `gl.rs` when it is used more than once.
- **Reading pixels**: `read_rgba()` and `read_rgba_from(fbo)` return RGBA bytes, top row first.
- **More threads**: `ctx.share_group()` gives a `ShareGroup` (`Send`). On another thread, `Headless::new_shared(&group, w, h)`
  makes a context there that shares **textures** with the first one (framebuffers and VAOs are not shared). The live
  switcher uses this to give each source and each output bus a thread of its own. Use `destroy()` when a shared context
  is done.
- **Windows**: build the context with `Headless::for_windows(w, h, native_display)`, then call
  `ctx.create_window_surface(native_window, vsync)` (macOS: a `CALayer`, X11: the window id). `present(&win, w, h)`
  scales the offscreen frame into the window with black bars and swaps. `present_from(...)` presents any framebuffer.
- **Serializing GL** (`gl::SERIALIZE`): some drivers break when contexts of one share group are used from several
  threads at once (ANGLE on its OpenGL backend). With `SERIALIZE` set, each thread takes a turn:
  - `let _t = ctx.turn();` makes the context current and holds a fair (ticket) lock until `_t` is dropped. It returns
    `None` and does nothing when GL is not serialized.
  - `gl::without_turn(|| …)` runs work that uses no GL (file reads, decoding, waiting on a channel) without the turn,
    so other threads can render in the meantime. Wrap any blocking call in it.
  - `gl::let_others()` goes inside long GL work (loading a patch) and lets waiting threads go first after about 3 ms.
- **Tests** that create a context take `gl::TEST_LOCK` first, since ANGLE breaks when test threads interleave.
  `g.live_objects()` counts programs, buffers and textures, which helps find leaks.

### `content`: the `Content` trait

What a source gives the player. Its thread has the GL context current while it calls these methods:

| method                      | meaning                                                                                 |
|-----------------------------|-----------------------------------------------------------------------------------------|
| `frame(time, fbo)`          | render the frame `time` seconds after the start into `fbo` (at the size it was loaded for) |
| `set_live()`                | it runs live now: a frame that never ends panics instead of stalling, images load in the background |
| `params() -> Vec<Param>`    | its controls (the switcher's SEL strip and web UI)                                      |
| `set_param(name, &Json)`    | a control's value, used from the next frame on                                          |
| `number(name)`              | a number it publishes (a cables patch's variables, e.g. `outSeconds`)                   |
| `take_log()`                | log lines since the last call                                                           |
| `note()`                    | what it can't do, if anything (`"unsupported: …"`)                                      |

Only `frame` is required. A `Param` has a `name`, a `label`, a `kind` and a `default` (JSON). The `ParamKind` decides
the JSON form of the value:

| `ParamKind`          | value                                                  |
|----------------------|--------------------------------------------------------|
| `Float {min, max}`   | number                                                 |
| `Bool`               | bool                                                   |
| `Choice {values, labels}` | number                                            |
| `Color`              | `[r, g, b, a]` (0..1)                                  |
| `Point {min, max}`   | `[x, y]`                                               |
| `Text`               | string                                                 |
| `Event`              | true for one frame                                     |
| `Image`              | file name in the patch's folder, or `"show:<path>"`    |

`Param::to_json()` is the form the web page gets.

### `image` and `png`

- `image::decode(&bytes) -> Result<Rgba, String>`: PNG, JPEG or WebP, detected from the content and not the file name.
  `Rgba { width, height, data }` is RGBA8, top row first, straight alpha. This is what Chrome hands WebGL with
  premultiplyAlpha "none". Images with an embedded ICC profile (e.g. Display P3) are converted to sRGB.
- `png::encode_rgba(w, h, &rgba) -> Vec<u8>`.

### `audio`

The live audio inputs and the AnalyserNode maths behind the WebAudio ops, ISF audio and beat detection.

- **Opening**: `audio::input(label) -> Option<Arc<AudioIn>>` opens a device whose name contains `label` (case
  insensitive; `"Default"` for the system input), or falls back to the default input. It opens a device only when
  `audio::LIVE` is set. The switcher (`laterna <show>`) sets it, while renders (conformance, ProRes) analyse silence, like the reference
  page does.
- **Device spec**: `audio::SPEC` (from `--audio-in "<name>[:<channels>]"`, e.g. `"Scarlett:1,2"`) overrides the device
  every patch names. `audio::select(Some(spec))` switches all patches to one input at run time, including the ones
  already running.
- **Sharing and reconnecting**: each device has one stream per process, on its own thread, and all readers share its
  ring buffer of mono samples (32768). A device that is unplugged goes silent and is opened again when it comes back.
- **`AudioIn`**: `latest(n)` gives the newest `n` samples, scaled by this thread's `audio::set_level`.
  `since(&mut seen)` gives the samples that came after `seen`. Also `sample_rate()` and `delivered()`.
- **`Analyser`**: Chrome's RealtimeAnalyser, with the fields `fft_size`, `smoothing`, `min_db` and `max_db` (defaults
  2048 / 0.8 / -100 / -30). `analyse(&samples)` returns `(frequency_bytes, time_domain_bytes)`, like
  `getByteFrequencyData` / `getByteTimeDomainData`.
- `audio::devices()` returns `(name, channels)` for each input. `audio::list()` prints them (`laterna devices audio`).

### `video` (feature `video`)

- `Video::open(path, looping) -> Result<Video, String>` starts a decoder thread. `width`, `height` and `duration` are known
  right away.
- `frame_at(t) -> Option<&Frame>` returns the frame showing at `t` seconds, with `Frame { time, rgba }` (RGBA, top row
  first). It blocks until that frame is decoded, so renders are exact. While a video loops, `t` keeps running past
  `duration` (the second pass of a 2 s clip is 2..4 s). Going back in time, or more than 2 s forward, seeks.
- `seek(t)` and `at_end()`.
- YUV is converted with the stream's matrix and range, like Chrome. Alpha (ProRes 4444, VP9 with alpha) is kept.
  Audio is not played.

### `mixer`

Blends textures on the GPU into a framebuffer. All pictures are premultiplied RGBA.

- `RenderTarget::new(&g, w, h)` creates a colour texture + depth framebuffer to render a content into. Its fields are
  `fbo` and `texture`. Call `delete(&g)` when done.
- `Mixer::new(&g)`, then:
  - `weighted_sum(&g, fbo, w, h, &[(tex, weight), …])` clears `fbo` and adds up the layers, alpha included. This is the
    cross-dissolve: `[(a, 1.0 - t), (b, t)]`.
  - `over(&g, fbo, w, h, &[(tex, weight), …])` lays layers over what `fbo` already holds (premultiplied "over"). The
    switcher's downstream keys use it.
  - `dim(&g, fbo, w, h, factor)` scales the colour and keeps the alpha (brightness, fade to black).
  - `upscale(&g, fbo, w, h, tex, dither, seed)` scales a smaller render up bilinearly. With `dither`, a fine noise hides
    steps in gradients.
- `Curve::{Linear, Smooth}.apply(t)` maps fade progress to opacity.

### `pack`

Turns a rendered frame into the bytes an output card wants. A shader does the conversion, so the CPU only copies.

- `Packer::new(&g, w, h, Format::Bgra | Format::Yuv422 { rec601 }, key)`: `key` packs the alpha as grey (the key output
  of fill + key). YUV is 8-bit 4:2:2 "2vuy", limited range, Rec. 709 (Rec. 601 for SD), with the same bytes as
  `native/decklink_shim.cpp`.
- `packer.push(&g, src_fbo, |bytes, stride| …)` packs `src_fbo` and hands you the frame from `RING - 1` (= 2) pushes ago,
  rows top first, without stalling on the GPU. It puts back the GL state the engine caches.
- `Readback::new(&g, w, h)` / `push(...)` does the same asynchronous readback for plain RGBA8 (rows bottom-up).

## Conventions

- Errors are `Result<_, String>`, readable messages for the log or the UI.
- GL objects are freed explicitly (`delete(&g)` / `destroy()`), not in `Drop`, because a `Drop` cannot know whether its
  context is current.
- RGBA byte buffers are top row first unless the doc says otherwise. GL framebuffers are bottom-up.

## Tests

```sh
cd player && cargo test --release -p laterna-core
```

The GL tests need a working EGL (see above). On macOS that means ANGLE next to the test binary, which
`mise run player:build` sets up.
