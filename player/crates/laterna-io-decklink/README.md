# laterna-io-decklink

**Frames out of a Blackmagic DeckLink card (SDI / HDMI), as fill, key or both.**

An adapter: it implements the switcher's `laterna_core::output::Output` port for DeckLink cards. macOS and Linux;
the laterna binary's feature `decklink` (on by default) turns it on.

## DeckLink, briefly

A **DeckLink** card (Blackmagic Design) sends video over SDI or HDMI cables to broadcast gear: vision mixers (an
ATEM), recorders, LED processors. The cable runs in a fixed **mode**, e.g. `1080p50`: 1920 × 1080 pixels, 50 full
frames per second. The card has its own clock: it shows exactly one frame per 1/50 s, so the program hands it frames
**ahead** (scheduled: "show this at frame n") and must keep its queue filled. A full queue means "wait".

Graphics over a camera picture need two signals: **fill** (the colours) and **key** (how opaque each pixel is, as
grey: white = opaque, black = transparent). The mixer cuts the fill into its picture where the key is white.

```
 rendered frame (RGBA)          fill (colours)             key (alpha as grey)
 ┌────────────────────┐        ┌────────────────────┐     ┌────────────────────┐
 │                    │        │                    │     │                    │
 │ ▓▓ Jane Doe ▓▓▓▓   │  ───►  │ ▓▓ Jane Doe ▓▓▓▓   │     │ ████████████████   │
 └────────────────────┘        └────────────────────┘     └────────────────────┘
   alpha 0 around it             one output / connector      another one
```

A **spec** names an output: `<device>[:<mode>][:fill|key|fillkey|internal][:psf]`. `device` is an index or part
of the card's name (`laterna devices decklink` lists them), `mode` defaults to `1080p50`. `fill` sends the colours,
`key` the alpha as grey; `fillkey` uses the card's keyer to send both on its two connectors from one frame; `internal`
keys over the card's own input. In the switcher, the Outputs page routes an ME's feed to DeckLink specs; the ME opens
them together and hands every frame it renders to each of them.

## Core Idea: two separate tools

```
 A  playout
 "0:1080p50:fill", "1:1080p50:key"
   ──► DeckLinkOutput::open_all(&[specs]) ──► Vec<DeckLinkOutput>   (each one an Output; one group, started together)
 every frame:  out.present(&ctx, fbo, index)
   ──► laterna_base_gl::pack on the GPU (YUV 4:2:2, or BGRA for the keyers; key: alpha as grey)
   ──► read back without waiting (two frames later) ──► the group's sender thread ──► the card's queue ──► cable
   blocks while the queues are full: the card's clock paces the loop (frame_rate())

 B  the wizard: how is the card cabled?
 wizard::page(simulate, memory, ask) ──► question (JSON) ──► ask ──► answer {"pick": n} ──► … ──► result: specs to use
```

**A** is all the switcher needs to play out. **B** is a separate helper on the Outputs page: the SDK does not say
which physical connector a device sends on, so the wizard shows a test pattern on each and asks what the monitors show.

## A: playout (`DeckLinkOutput`)

Input: specs to open, then a frame per tick, as a framebuffer of a GL context of the mode's size. Example: five
seconds of a half-transparent red test card as fill + key.

```rust
use laterna_base_gl::{OffscreenGlContext, COLOR_BUFFER_BIT, FRAMEBUFFER};
use laterna_core::output::Output;
use laterna_io_decklink::DeckLinkOutput;

// fill on device 0, key on device 1; opened together, they start on the same frame
let mut outs = DeckLinkOutput::open_all(&["0:1080p50:fill", "1:1080p50:key"])?;
let (w, h) = outs[0].size().unwrap(); // 1920 x 1080: the context must have the mode's size
let ctx = OffscreenGlContext::new(w, h)?;
for index in 1..=250 {
    // what a content would draw: red at alpha 0.5 (premultiplied, as cables renders: rgb already times alpha)
    unsafe {
        (ctx.gl.BindFramebuffer)(FRAMEBUFFER, ctx.fbo);
        (ctx.gl.ClearColor)(0.5, 0.0, 0.0, 0.5);
        (ctx.gl.Clear)(COLOR_BUFFER_BIT);
    }
    for o in outs.iter_mut() {
        o.present(&ctx, ctx.fbo, index)?; // blocks while the card's queue is full: 250 frames take 5 s
    }
}
```

Output: the frames on the cables, and what the switcher reads to pace itself.

```rust
let fps: Option<f64> = outs[0].frame_rate(); // Some(50.0): present() returns at this rate
for o in outs.iter_mut() {
    o.close(&ctx); // GL objects go, while the context is current
}
drop(outs); // the queued frames go out; prints "decklink 0:1080p50:fill: 250 frames out, 0 late, 0 dropped"
println!("{}", laterna_io_decklink::list()); // devices and their modes, as text
let driver: Option<String> = laterna_io_decklink::driver_version(); // None: Desktop Video is not installed
```

## B: the wizard (`wizard::page`)

Input: a function that shows a question and returns the answer. Output: the specs to open.

```rust
use serde_json::{json, Value};

// simulate = true: a fake card, the test pattern written as PNG files to the temp folder
let result: Value = laterna_io_decklink::wizard::page(true, None, &mut |q: Value| {
    if let Some(r) = q.get("result") {
        println!("use {}", r["outputs"]); // [{"decklink": "0:1080p25:fillkey", "names": [...]}]
        return Ok(json!({"me": "A", "feed": "keys"})); // which ME and feed gets them (merged into the result)
    }
    println!("{}: {} {}", q["step"], q["prompt"], q["items"]); // e.g. "Step 2 of 3: Video format", "Format:", […]
    Ok(json!({"pick": q["initial"]})) // the item chosen (here the suggested one)
})?;
```

`memory` (a file) remembers the connectors found, per card and configuration. The page side is the laterna binary's
`src/live/decklink_wizard.rs`.

## Build

`build.rs` compiles a C ABI shim (`native/decklink_shim.cpp`) over the SDK headers in `vendor/decklink` (SDK 16.6;
`mise run decklink:sdk` updates them). The driver is loaded at run time: without Desktop Video, opening reports that
no driver is installed. `cargo test` only runs the simulated wizard; test real cards by hand after changes here.
