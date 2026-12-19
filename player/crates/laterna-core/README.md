# laterna-core

The centre of Laterna Live in the sense of ports and adapters: what every adapter (outputs, control surfaces,
storage) depends on, and what depends on none of them.

## What does not belong here

- **No file access**, no sockets, no devices, no windows. Reading `show.json`, serving the page, a DeckLink card,
  Syphon: those are adapters (`laterna-io-*`, `laterna-store-folder`, later `laterna-control-*`) that implement or use the
  ports defined here.
- **Nothing a content crate needs.** Content builds on `laterna-content` and `laterna-base-*`; if a content crate
  wants something from here, it belongs in base.
- Not a place for "somehow shared" code: that is how the old `laterna-core` (now base-gl, base-media, content)
  grew. Pure algorithms go to `laterna-algo-*`.

## What it is (for now)

The switcher itself (today `src/live/` in the binary: show clock, source threads, MEs, keys) moves in later. Here now:

- **the show's data**: `show_config` (what show.json says, checked: `ShowConfig`, `MeSpec`, `MeConfig`, `Group`),
  `route` (which output shows which feed of which ME), `catalog` (the `Scene`s: one column of the grid each),
  `show_state` (what is kept between runs), `layers` (the columns of an ME's layers);
- **the ports**: `output::Output` (the io crates), `store::Store` (laterna-store-folder);
- **`mixer`**: blends rendered pictures on the GPU. All pictures are premultiplied RGBA textures.

## What it hides

The state's JSON (the format `layout.json` version 3 had; the page reads it as "layout"): `ShowState` reads and
writes it with serde, keeps fields it does not know (`other`), and `clean`s what makes no sense (a cap of 0 fps, a
scale of a third, a row that does not exist, brightness above 1). Control values and follows stay JSON: their type is
the control's.

## Public interface

- **`ShowState`**: `from_json` / `to_json`; `set_layout(Layout::parse(page_json)?)` (the page's order, buttons,
  caps, scales, layers, names; the rest stays); per scene `values`, `set_value(s)`, `presets`, `store_preset`,
  `preset`, `follows`, `set_follows`, `kept_follows`; per ME `brightness`, `last_on`, `rename_mes`; `visible(me, row,
  scene)`. `per_frame(restart_backgrounds) -> PerFrame`: what an ME reads in every frame (`cap`, `scale`, `restart`,
  `brightness`), small enough to swap as a whole when it changes.
- **`trait Store`**: `load() -> Result<ShowState, String>`, `save(&ShowState)` (returns at once), `flush()`.
  `store::testing::MemoryStore` keeps it in memory.
- **`Catalog::new(root, groups, scan)`**: `scenes()` (an `Arc<Vec<Scene>>`, lock-free), `find(id)`, `rescan()`,
  `generation()` (changes with every rescan). `key_by_name(name)`: `key-…` / `lt-…` scenes are keys by default.
- **`layers::layers(state, me, scenes, keys)`**: per layer, per column, the scene's index.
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

Depends on `laterna-base-gl`, serde, arc-swap and parking_lot.
