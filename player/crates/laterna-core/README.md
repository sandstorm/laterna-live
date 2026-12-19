# laterna-core

The centre of Laterna Live in the sense of ports and adapters: what every adapter (outputs, control surfaces,
storage) depends on, and what depends on none of them.

## What does not belong here

- **No file access**, no sockets, no devices, no windows. Reading `show.json`, serving the page, a DeckLink card,
  Syphon: those are adapters (`laterna-io-*`, later `laterna-store-*`, `laterna-control-*`) that implement or use the
  ports defined here.
- **Nothing a content crate needs.** Content builds on `laterna-content` and `laterna-base-*`; if a content crate
  wants something from here, it belongs in base.
- Not a place for "somehow shared" code: that is how the old `laterna-core` (now base-gl, base-media, content)
  grew. Pure algorithms go to `laterna-algo-*`.

## What it is (for now)

Step 4 of the restructuring (docs/agent-notes/restructure-2026-12-19.md) left two things here; the switcher itself
(today `src/live/` in the binary: show clock, source threads, MEs, keys, routing) moves in later.

- **`mixer`**: blends rendered pictures on the GPU. All pictures are premultiplied RGBA textures.
- **`output`**: the `Output` port the io crates implement (`laterna-io-decklink`, `laterna-io-syphon`; the binary's
  PNG sequence for tests).

## Public interface

- **`Mixer::new(&g)`**, then into a framebuffer `fbo` of `w`×`h`:
  - `weighted_sum(&g, fbo, w, h, &[(tex, weight), …])`: clears and adds up the layers, alpha included; the
    cross-dissolve is `[(a, 1.0 - t), (b, t)]`.
  - `over(&g, fbo, w, h, &[(tex, weight), …])`: premultiplied "over" what `fbo` holds (the keys).
  - `dim(&g, fbo, w, h, factor)`: colour scaled, alpha kept (brightness, fade to black).
  - `upscale(&g, fbo, w, h, tex, dither, seed)`: a smaller render scaled up bilinearly, with optional dither.
  - `delete(&g)`. `Curve::{Linear, Smooth}.apply(t)` maps fade progress to opacity.
- **`trait Output`**: `present(&mut self, &Context, src_fbo, index) -> Result<(), String>` (required), `close(&Context)`
  while the context is current, `retire(self: Box<Self>)` to let go of a failed output without waiting,
  `frame_rate()` (an output with its own clock paces the ME), `size()` (a fixed video mode).
- **`output::retire_on_thread(o)`** drops a failed output on a thread of its own (a card can take seconds to stop);
  **`output::join_retired()`** waits for them before a card is opened again, and at the end.

```rust
use laterna_base_gl::{Context, GLuint};
use laterna_core::output::Output;

/// Counts frames instead of sending them anywhere.
struct Counter(u64);

impl Output for Counter {
    fn present(&mut self, _gl: &Context, _src: GLuint, index: u64) -> Result<(), String> {
        self.0 = index;
        Ok(())
    }
}
```

Depends on `laterna-base-gl` only.
