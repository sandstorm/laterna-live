# laterna-base-media

Pictures and sound for any audio / video program; it knows nothing of shows or patches. Image decoding the way
Chrome does it, PNG encoding, a 5x7 pixel font, live audio input shared per device, and video file decoding.

## What it hides

- Detecting PNG / JPEG / WebP from the bytes (exports ship WebP files named `.jpg`), and converting images with an
  embedded ICC profile (Display P3, …) to sRGB, as the browser does (`moxcms`).
- Audio devices (`cpal`): one capture stream per device for the process, on a thread of its own, mixed to mono into
  a shared ring; a device that is unplugged goes silent and is opened again when it is back.
- FFmpeg (feature `video`): a decoder thread per video, YUV to RGBA with the stream's matrix and range, alpha kept
  (ProRes 4444, VP9), seeking, looping. While it waits for a frame it gives up the GL turn
  (`laterna_base_gl::without_turn`), so the feature also pulls in laterna-base-gl.

## Public interface

- **`image::decode(&bytes) -> Result<Rgba, String>`**: `Rgba { width, height, data }`, RGBA8, top row first, straight
  alpha (what Chrome hands WebGL with premultiplyAlpha "none").
- **`png::encode_rgba(w, h, &rgba) -> Vec<u8>`**.
- **`pixelfont::text(px, w, "TEXT", x, y, bw, bh, rgba)`**: text in a 5x7 pixel font, scaled to fit a box (test
  patterns); `glyph(c)` one character's rows.
- **`audio::input(label) -> Option<Arc<AudioIn>>`**: the device whose name contains `label` (`"Default"`: the system
  input), else the default input. Opens devices only when `audio::LIVE` is set (the switcher); renders analyse
  silence like the reference page. `audio::SPEC` (`--audio-in "<name>[:<channels>]"`) overrides what patches name;
  `audio::select(Some(spec))` switches every reader at run time.
- **`AudioIn`**: `latest(n)` (the newest `n` samples, scaled by this thread's `audio::set_level`), `since(&mut seen)`,
  `sample_rate()`, `delivered()`. `AudioNode { input, gain }`: a Web Audio node's samples.
- `audio::devices()` → `(name, channels)`; `audio::list()` prints them (`laterna devices audio`).
- **`video::Video::open(path, looping)`** (feature `video`): `width`, `height`, `duration` at once; `frame_at(t)` →
  `Frame { time, rgba }`, blocking until that frame is decoded (renders are exact); `seek(t)`, `at_end()`.

```rust
use laterna_base_media::{image, png};

let img = image::decode(&std::fs::read("photo.jpg")?)?;
std::fs::write("photo.png", png::encode_rgba(img.width, img.height, &img.data))?;
```

Feature `video` (default) links the system FFmpeg (`brew install ffmpeg`; Linux: the `libav*-dev` packages).
Errors are `Result<_, String>`, readable for the log.
