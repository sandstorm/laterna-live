# laterna-io-decklink

**Frames out of a Blackmagic DeckLink card (SDI / HDMI), as fill, key or both.**

An adapter: it implements laterna-core's `laterna_core::ports::Output` port for DeckLink cards. macOS and Linux.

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

A **spec** (laterna-core's `DeckLinkSpec`) names an output: `<device>[:<mode>][:fill|key|fillkey|internal][:psf]`. `device` is an index or part
of the card's name (`devices()` has them), `mode` defaults to `1080p50`. `fill` sends the colours,
`key` the alpha as grey; `fillkey` uses the card's keyer to send both on its two connectors from one frame; `internal`
keys over the card's own input. Outputs opened together (`open_all`) start on the same frame and stay in step.

## Core Idea: two separate tools

```
 A  playout
 "0:1080p50:fill", "1:1080p50:key"
   ──► DeckLinkOutput::open_all(&[specs], frames) ──► Vec<DeckLinkOutput>   (each one an Output; one group, started together)
 every frame:  out.present(&ctx, &picture, index)
   ──► laterna_base_gl::pack on the GPU (YUV 4:2:2, or BGRA for the keyers; key: alpha as grey)
   ──► read back ──► the card: the frame it shows, and those that wait (CardFrames, 3 together) ──► cable
 after the group's last output: blocks until the cards are done with a frame, so their clock paces the loop (frame_rate()).
 A frame is rendered only then: at 50 fps with 3 frames it is on the cable 40 ms later. With fewer the delay is shorter, and
 a frame that takes long to render is seen sooner

 B  the wizard: how is the card cabled?
 wizard::page(simulate, memory, ask) ──► WizardQuestion ──► ask ──► WizardAnswer ──► … ──► the last question: the result, specs to use
```

**A** is all it takes to play out. **B** is a separate helper: the SDK does not say
which physical connector a device sends on, so the wizard shows a test pattern on each and asks what the monitors show.

## A: playout (`DeckLinkOutput`)

Input: specs to open, then a frame per tick, as a picture of a GL context (scaled if it has another size than the mode). Example: five
seconds of a half-transparent red test card as fill + key.

```rust
use laterna_base_gl::{OffscreenGlContext, Picture, COLOR_BUFFER_BIT, FRAMEBUFFER};
use laterna_core::FrameRate;
use laterna_core::ports::Output;
use laterna_io_decklink::{CardFrames, DeckLinkOutput};

// fill on device 0, key on device 1; opened together, they start on the same frame
let mut outs = DeckLinkOutput::open_all(&[&"0:1080p50:fill".into(), &"1:1080p50:key".into()], CardFrames::default())?;
let (w, h) = outs[0].size().unwrap(); // 1920 x 1080: a picture of this size is sent as it is
let ctx = OffscreenGlContext::new(w, h)?;
for index in 1..=250 {
    // what a source would draw: red at alpha 0.5 (premultiplied, as cables renders: rgb already times alpha)
    unsafe {
        (ctx.gl.BindFramebuffer)(FRAMEBUFFER, ctx.fbo);
        (ctx.gl.ClearColor)(0.5, 0.0, 0.0, 0.5);
        (ctx.gl.Clear)(COLOR_BUFFER_BIT);
    }
    for o in outs.iter_mut() {
        o.present(&ctx, &Picture::whole(ctx.fbo, (ctx.width, ctx.height)), index)?; // the last one waits for the cards: 250 frames take 5 s
    }
}
```

Output: the frames on the cables, and the card's frame rate, which paces the loop that presents.

```rust
let rate: Option<FrameRate> = outs[0].frame_rate(); // Some(50/1), 1080p59.94: 60000/1001; present() returns at this rate
for o in outs.iter_mut() {
    o.close(&ctx); // GL objects go, while the context is current
}
drop(outs); // prints "decklink 0:1080p50:fill: 250 frames out, 0 late, 0 dropped"
for device in laterna_io_decklink::devices() {
    println!("{}", device); // its index, name and modes, as text
}
let driver: Option<String> = laterna_io_decklink::driver_version(); // None: Desktop Video is not installed
```

## B: the wizard (`wizard::page`)

Input: a function that shows a question and returns the answer (laterna-core's types). Output: its last question, the specs
to open.

```rust
use laterna_core::api::wizard::{WizardAnswer, WizardQuestion};

// simulate = true: a fake card, the test pattern written as PNG files to the temp folder
laterna_io_decklink::wizard::page(true, None, &mut |question| match question {
    WizardQuestion::Result { result } => {
        println!("use {:?}", result.outputs); // [WizardOutput { decklink: "0:1080p25:fillkey", names: [...] }]
        Ok(WizardAnswer::OnAir { me: "A".into(), feed: "dsks".into() }) // which ME and feed gets them
    }
    WizardQuestion::Pick(screen) => {
        println!("{}: {} {:?}", screen.step, screen.prompt, screen.items); // e.g. "Step 2 of 3: Video format", "Format:", […]
        Ok(WizardAnswer::Pick { pick: screen.initial }) // the item chosen (here the suggested one)
    }
})?;
```

`memory` (a file) remembers the connectors found, per card and configuration.

## Build

`build.rs` compiles a C ABI shim (`native/decklink_shim.cpp`) over the SDK headers in `vendor/decklink` (SDK
16.6). The driver is loaded at run time: without Desktop Video, opening reports that
no driver is installed. `cargo test` only runs the simulated wizard; test real cards by hand after changes here.
