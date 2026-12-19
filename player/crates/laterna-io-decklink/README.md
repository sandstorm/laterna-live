# laterna-io-decklink

Blackmagic DeckLink playout (SDI / HDMI) as an output of the switcher: it implements `laterna_core::output::Output`.
Also the wizard that finds out how a card is cabled and which of its configurations to use. macOS and Linux; the
laterna binary's feature `decklink` (on by default) turns it on. Depends on laterna-core and base only.

## What it hides

- The SDK: a C ABI shim (`native/decklink_shim.cpp`) over the vendored headers (`vendor/decklink`, SDK 16.6,
  `mise run decklink:sdk` updates them), compiled by `build.rs` with `cc`. The driver (Desktop Video) is loaded at run
  time; without it, outputs report that no driver is installed.
- Modes, pixel formats and keyers: 8-bit YUV 4:2:2 without a keyer, BGRA for the card's keyers (`fillkey`,
  `internal`), the alpha as grey for a separate key output; packed on the GPU (`laterna_base_gl::pack`) and read back
  asynchronously.
- Pacing: one sender thread per group of outputs opened together (an ME) schedules frames on the cards in order, so
  the outputs stay in step and a full queue never holds up the frame; the cards' clock still paces the ME
  (`frame_rate()`). A failed card is closed on a thread of its own (`retire`).
- The wizard's knowledge: which connector a device sends on (the SDK does not say, so it shows a test pattern and
  asks), the Duo 2's bracket, which formats allow the keyer, switching the card's profile and back.

## Public interface

- **`DeckLinkOutput::open(spec)`** / **`open_all(&[spec])`** (one group, in step). A spec is
  `<device>[:<mode>][:fill|key|fillkey|internal][:psf]`: device index or part of its name, mode `1080p50` / `Hp50`.
  It is an `Output` (`present`, `close`, `retire`, `frame_rate`, `size`).
- **`driver_version()`**, **`list()`** (devices and modes as text, `laterna devices decklink`), **`specs()`**
  (`"<device>:<mode>"` for every pair, shell completion).
- **`wizard::page(simulate, memory, ask)`**: runs the wizard question by question. `ask` gets each question as JSON
  and returns the page's answer; the last question carries the result (mode, cabling, `outputs` as specs).
  `memory`: the file the identified connectors are remembered in, per card and configuration. `simulate`: a fake card,
  the test pattern written as PNG files.
- **`wizard::print_card()`**: the card's configuration as text; **`wizard::pattern(w, h, fill, key)`**: the test
  pattern's pixels.

```rust
use laterna_core::output::Output;

let mut outs = laterna_io_decklink::DeckLinkOutput::open_all(&["0:1080p50:fill", "1:1080p50:key"])?;
for o in outs.iter_mut() {
    o.present(&ctx, ctx.fbo, frame)?; // the frame in ctx's framebuffer, on every output of the group
}
```

The page side of the wizard (the Outputs page, closing the show's DeckLink outputs while it runs) is the laterna
binary's `src/live/decklink_wizard.rs`. Real cards: test with hardware after changes here; `cargo test` only runs
the simulated wizard.
