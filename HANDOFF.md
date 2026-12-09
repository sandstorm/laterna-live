# Handoff: context from the build sessions (Dec 2026)

This project was built in a cloud VM (2 cores, **no GPU**, Mesa llvmpipe, headless Chrome, no crates.io access).
This file collects the context a new session needs: what was asked, what was decided and why, what was verified,
and what is known to be imperfect.

## What was asked, in order

1. A native macOS/Linux renderer for cables.gl that can output fullscreen; UI stays in the browser.
   Electron/web stacks rejected → native, max performance, no JS engine; ops ported natively (Rust chosen; C/C++/Go/Zig
   were options — Rust was the toolchain available and fits the safety/perf goal).
2. A conformance suite measuring what is supported and whether output matches, using public cables examples, plus
   small example patches that run in both the old (JS) and new (native) runtime as a proper test suite.
3. No Python; mise tasks in a readable language → TypeScript on Node 22, no npm deps.
4. Before/after performance measurement, mainly for big patches → `mise run bench` with generated stress patches.
   (Can't be measured meaningfully in the VM; owner will benchmark on real hardware.)
5. Outer Rust logic to blend between patch files (cross-dissolve / Überblendung) → `mixer.rs`, `cables-native mix`.
6. Outputs: Syphon, HDMI, Blackmagic DeckLink (1 channel without alpha, or 2 channels fill+key), alpha also via two
   HDMI outputs, and ProRes 4444 with alpha for BMD hardware players → ProRes offline render done; live outputs
   designed (README "Live outputs", `output.rs`) but need hardware/SDKs.
7. More real-world ops; "no custom JPEG/PNG decoder, do font rendering with a lib, use Rust crates where they fit".
8. Cables animation / timeline support → done (keyframes, easings, loops, timer, timeline ops).

## Architecture decisions

- **Same patch JSON as cables** (what the editor saves/exports). The editor stays in the browser.
- **CGL port, not a WebGL emulator**: `cgl.rs` mirrors CGL (matrix stacks, CGL.Shader assembly with module
  placeholders, blend/depth/framebuffer stacks), so op shaders from cables are used unchanged.
- **GL via dlopen** of EGL + GLES3 (`gl.rs`): Mesa on Linux; ANGLE (Metal) on macOS: a pinned prebuilt from
  kivy/angle-builder (`conformance/fetch.ts`; Chromium ≥ 151 links ANGLE statically, so Chrome/Electron can't supply
  it), copied next to the binary; `CABLES_EGL`/`CABLES_GLES` override.
  Headless uses EGL surfaceless + an FBO. A windowed output will need a window surface (winit + EGL/ANGLE).
- **Reference = current cables from git**, loaded as native ES modules in headless Chrome via a small static server
  that wraps shader text as modules (no webpack). Driven over the DevTools protocol with Node's WebSocket.
- **Deterministic frame protocol** (PROTOCOL.md): virtual clock at 10 s + k/60, performance.now +0.1 µs per call,
  seeded LCG Math.random, preserveDrawingBuffer. The patch timer therefore reads k/60 − 1.1 µs at frame k
  (`TIMER_START_EPS` in engine.rs mirrors it).
- **Scoring**: SSIM on 8×8 luma blocks + share of pixels off by > 24/255. match ≥ 0.98 & ≤ 0.5 %; close ≥ 0.9 & ≤ 5 %.

## Verified results (VM, llvmpipe)

- Op cases: 43 → 39 match, 4 close (EdgeDetection on noise; 3 TextTexture cases due to glyph hinting).
- Mixer: crossfade equals A·(1−t)+B·t within 0.5/255.
- Negative test: swapping a frame is flagged "differ" (the comparison isn't vacuous).
- Benchmarks (graph-only, CPU): native 4–8× faster than JS; full numbers in README. Draw timings in a VM are not
  meaningful.
- Corpus (8 public exports): all "differ" — mostly unported/old op versions, and old runtimes consume random numbers
  differently (31 draws per port/link uuid), so Math.random-dependent old exports can't match exactly. Target is
  patches made with current cables.

## Crates and the offline build

The VM couldn't reach crates.io but could reach GitHub, so crates were cloned from GitHub into `/home/claude/vendor`
and wired with `[patch.crates-io]` in `~/.cargo/config.toml` (sandbox only, not shipped). `player/Cargo.toml` lists
normal crates.io versions: serde_json 1, zune-core 0.5, zune-jpeg 0.5.15, zune-png 0.5.2, ab_glyph 0.2.32,
ttf-parser 0.25. `player/Cargo.lock` has since been generated with network access and is committed.
If a version doesn't resolve, bump to the latest compatible release — APIs used are small (see `image.rs`, `png.rs`,
`fonts.rs`).

## Text rendering details (fonts.rs, ops/text.rs)

- Font lookup: scans system font dirs (Linux /usr/share/fonts, ~/.fonts; macOS /System/Library/Fonts, /Library/Fonts,
  ~/Library/Fonts), reads family names with ttf-parser, picks closest weight, non-italic. Aliases mimic browser
  fallbacks (Arial→Liberation Sans/Arimo/Helvetica, Times New Roman→Liberation Serif/Tinos, monospace…).
  On macOS Arial/Helvetica exist natively, so reference and native should agree there too.
- Canvas metrics reproduced from Chrome measurements: "top" baseline = typoAscent/(typoAscent+typoDescent) em,
  rounded to 1/64 px; fontBoundingBox = rounded hhea ascent/descent relative to that; measureText width = sum of
  unhinted advances (+letterSpacing per char); glyph origins rounded to whole pixels.
- TextMesh_v2: global per-font atlas (1024², font size 360 shrinking by 5 until it fits), shared across ops, version
  counter forces mesh rebuilds like `font.lastChange`. Instanced draw (instMat mat4 at attribute slots 6–9,
  attrTexOffsets 10, attrTexSize 11, attrTexPos 12).
- TextTexture_v6: canvas emulated as coverage buffer → background fill + text colour composited premultiplied,
  uploaded un-premultiplied and flipped, like Chrome.

## Timeline/animation details (anim.rs, engine.rs frame(), ops/timeline.rs)

- Port JSON: `{"name": "posX", "animated": true, "anim": {"keys": [{"t": 0, "v": 1, "e": 0, "cp1": [..], "cp2": [..]}], "loop": 1}}`.
- Per frame: timer.update(now) → every animated port gets value_at(timeline time) (what lazy `get()` returns) →
  animFrame ops run (MainLoop renders) → change events for animated ports whose value changed (EVENT_RENDER_FRAME).
- Easing ids 0..28 as `Anim.EASING_*` (20 unused; 28 = clip, treated as absolute). Bounce in/out are the same curve
  in cables. Cubic spline is sampled into a 32-key linear Anim exactly like `AnimKey.easeCubicSpline`.

## Known imperfections

- TextTexture edge AA (no hinting). Clip keys. Key callbacks. Subpatches not flattened. No window output yet.
- `maxTexSize` hardcoded (16384) in TextTexture.
- Engine fires animated-port change events after the frame only (see TODO 5).

## Where things live

See README "Layout". Generated output in `out/` (reference frames, native frames, report). Exported plain patch
files for every case in `conformance/cases/patches/` (`mise run cases:export`) — handy to open in the cables editor.
