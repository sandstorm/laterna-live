# Handoff: context from the build sessions (Dec 2026)

This project was built in a cloud VM (2 cores, **no GPU**, Mesa llvmpipe, headless Chrome, no crates.io access).
This file collects the context a new session needs: what was asked, what was decided and why, what was verified,
and what is known to be imperfect.

**Name (2026-12-17):** the project is now **Laterna Live** (binary `laterna`, config `~/.config/laterna`, logs
`~/Library/Logs/laterna`). It is a live video and shader tool; cables is one content source
next to ISF and Shadertoy. Crates: `laterna-core` (GL, the `Content` trait, images, audio, video, mixer, output packing),
`laterna-cables` (cables.gl in Rust), `laterna-isf`, `laterna-shadertoy`. Environment variables start with `LATERNA_`.
The text "cables native" inside conformance cases stays, so the references stay valid.

## What was asked, in order

1. A native macOS/Linux renderer for cables.gl that can output fullscreen; UI stays in the browser.
   Electron/web stacks rejected → native, max performance, no JS engine; ops ported natively (Rust chosen; C/C++/Go/Zig
   were options — Rust was the toolchain available and fits the safety/perf goal).
2. A conformance suite measuring what is supported and whether output matches, using public cables examples, plus
   small example patches that run in both the old (JS) and new (native) runtime as a proper test suite.
3. No Python; mise tasks in a readable language → TypeScript on Node 22, no npm deps.
4. Before/after performance measurement, mainly for big patches → `mise run bench` with generated stress patches.
   (Can't be measured meaningfully in the VM; owner will benchmark on real hardware.)
5. Outer Rust logic to blend between patch files (cross-dissolve / Überblendung) → `mixer.rs`, `laterna mix`.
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
  it), copied next to the binary; `LATERNA_EGL`/`LATERNA_GLES` override.
  Headless uses EGL surfaceless + an FBO. A windowed output will need a window surface (winit + EGL/ANGLE).
- **Reference = current cables from git**, loaded as native ES modules in headless Chrome via a small static server
  that wraps shader text as modules (no webpack). Driven over the DevTools protocol with Node's WebSocket.
- **Deterministic frame protocol** (PROTOCOL.md): virtual clock at 10 s + k/60, performance.now +0.1 µs per call,
  seeded LCG Math.random, preserveDrawingBuffer. The patch timer therefore reads k/60 − 1.1 µs at frame k
  (`TIMER_START_EPS` in engine.rs mirrors it).
- **What fails takes only itself down** (live/, owner decisions 2026-12-16): a patch that crashes freezes on its last frame
  and the page warns; nothing cuts or reloads by itself (cue it again: a new copy). An output that fails is closed, the ME
  goes on at the same frame rate, both pages show it in red. It is opened again by itself (reopen.rs): every 3 s, up to
  every 60 s for one that keeps failing; "try now" does it at once. DeckLink cards open on a thread. An ME's DeckLink
  outputs reopen together (fill + key start on the same frame), but only once the failed one is known to open. The multiview and output windows are tried again every second. When the master ME
  stops ticking, the other MEs keep the show clock going (clock.rs).
- **A patch that hangs**: counts and sizes an op takes from a port go through `Engine::limit` (capped, logged once per op;
  use it in every new op that loops over or allocates by a port's number). A live frame with more than 250,000 triggers that
  goes on for 2 s longer panics, so it freezes like a crash. A frame stuck elsewhere (a vanished video file, the GL
  driver) cannot be ended: after 3 s the page says "hangs", and cueing the patch again loads a new copy. Quitting takes at most 20 s.
- **Shared by the process**: the index of the system's fonts and the loaded font files (fonts.rs; a font installed later is
  found after a restart), and one audio input per device (audio.rs: stays open, silent while the device is gone, opened
  again by itself). Every take makes a new engine, so what is slow to get must not belong to one.
- **Serialized GL**: a thread that reads a file, decodes or waits gives its turn up with `gl::without_turn` (do it in every
  new op that does so); loading gives it up between ops and before each shader compile (`gl::let_others`). One op or one
  compile still holds it. On ANGLE/Metal there are no turns and both do nothing.
- **DeckLink wizard on the page** (live/setup.rs): the questions are the terminal wizard's (decklink_setup.rs, `Ui::Page`), so
  there is one logic. `Routing.routes` keeps the old routing while the wizard has the cards; whatever ends it (cancel, error,
  panic, no page for 3 min) applies that again. A switched card profile is switched back first when it was not finished.
- **Beat** (live/beat.rs): own detector on `rustfft`; the crates found were very young or GPL (aubio). Onsets are weighted to
  the bass: with all bins equal it locked onto the hats between the kicks. Try it on a recording with the ignored test
  `recording` (LATERNA_AUDIO=…); two librosa examples (136 and 130 BPM) are found after 4 s and held. The tempo so far gets a
  bonus, and another one has to be heard for 4 s: without that it fell to 3:2 and 4:5 relatives in unclear passages. A value that
  follows is worked out in the source's thread at its frame, from the show clock's time, so it is as even as the picture.
  `audio::select` redirects every open input to the chosen one, so running patches change too.
- **Output windows wait for the refresh outside GL** (macOS, display.rs `Link`, bus.rs `wait_refresh`): a swap that waits
  for vsync holds ANGLE's lock, and every patch's GL calls (own threads, same share group) wait with it; patches with many
  passes missed frames at a few ms of work. A patch's cost tells computing (thread CPU time) and waiting apart.
- **A window's queue that is full stays full** at one frame a refresh (it fills while the window opens), and then every
  swap waits again: `SwapDelay` waits that time before the swap, without the lock. (Leaving out a frame to empty the
  queue does not work: it was full again after 3 s. Single slow swaps of 5–30 ms happen.) With a `Link`, dropped
  frames are the refreshes that came without a new picture, not loops over 1.5 periods.
- **Output displays, macOS** (display.rs; owner decision 2026-12-16): fullscreen outputs switch their display to the show's
  mode for the life of the app (`ConfigureForAppOnly`), look at it every second and warn. A display that was unplugged comes
  back with its own mode: the page warns, F switches it again after the output was closed (O). Output windows are opaque
  (window.rs `plain_output`), so macOS can show them without compositing; whether that happens is not measured.
- **Images set live** (`Engine::background_loading`, texture ops): decoded on a thread, the old one stays until then.
  Loading a patch and renders still wait for them. glTF files, GltfTexture and FontFile are read on the source's thread.
- **Animation time** (live and `play` with vsync) advances by whole frame periods per tick of the show clock (steady.rs),
  never from the moment a thread renders: no judder, video shows every frame once. `render` uses frame / fps as before.
- **GL objects free themselves**: `Mesh` and the program cache of `Cgl` on drop, like textures. Sources share objects with
  the MEs' contexts, so anything a patch makes and does not free stays until the switcher quits. No GL objects in
  thread-locals (they are dropped after the context). Test: `dropped_sources_free_their_gl_objects`.
- **Switcher model** (live/, Dec 2026): sources are one pool per show (groups = folders; ids = paths below the show),
  any ME takes any patch. `pool.rs` shares a running source between MEs of the same size (registry of `Weak<Source>`
  keyed by patch, save time and size; a save makes a new key, so both MEs reload into one new source). A source's
  slots take one reader per ME (`slots.rs`, 4 slots; the writer skips a tick when all are busy). Dropping a source
  never joins its thread (it needs GL turns to free its objects; joined at the end). One show clock (`clock.rs`):
  the master ME advances it, the others wait for its ticks; sources render per tick, so a shared one renders once.
  A re-hold for restart on take (a fresh source) only when no other ME holds the running one.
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
- Random (2026-12-10, owner's call): the reference page gives cables' uuids (helper.uuid, used by meshes, textures,
  geometries, anims, loading tasks; ~31 draws each) their own generator instead of the seeded Math.random. Modelling
  those internal draws natively worked but broke whenever cables changed (MemProfilerItem added 31 per mesh and
  geometry). Now only op code shares the seeded stream; `play` seeds from the clock. Old exports' runtimes are covered too
  if their uuid uses the same template string (the wrapper keys on it); not checked.
  The random texture behind GLSL `cgl_random` (256x256x3 draws on first bind) likewise gets a fresh generator per
  texture (seed 2345678, hooked on CGL.Texture.getDefaultTextureData in `__conf.step`; HARNESS_VERSION 3): its content
  depended on how many numbers ops had drawn before (r5-gradient-noise).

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
- Load frames: when a reference's loading stalls for 1 s it runs frames at t=0 (`meta.json` loadFrames, often
  from loading tasks finished by a real-time setTimeout). native.ts passes `--load-frames n`, and the player runs
  them before frame 1, so stateful ops (TriggerLimiter, counters, feedback) start from the same state.
- Timers are virtual on the reference page (HARNESS_VERSION 4, PROTOCOL.md "Timers"); before that they ran on real
  time, so a 2 s Interval fired whenever Chrome happened to be slow (sticker-design, trig-delayed). Native timer ops
  schedule with `Engine::timeout_due` and set `e.timer_now` while their callback runs.

## Known imperfections

- TextTexture edge AA (no hinting). Clip keys. Key callbacks. Subpatches not flattened. No window output yet.
- `maxTexSize` hardcoded (16384) in TextTexture.
- Engine fires animated-port change events after the frame only (see TODO 5).

## Where things live

See README "Layout". Generated output in `out/` (reference frames, native frames, report). Exported plain patch
files for every case in `conformance/cases/patches/` (`mise run cases:export`) — handy to open in the cables editor.

- cables `EventTarget.off(id)` removes every listener of that event whose id *starts with* the id (ids come from one
  global counter, so `off("4")` also drops "41"). Several Var getters on one variable can lose their subscription when
  one re-subscribes (seen with VarGetArray v1 + VarGetArray_v2). Not modelled natively (it would need every `on()` call in
  the core); vars-array-getset gives each getter its own variable.
- MainLoop "FPS Limit": cables' CglRenderLoop skips whole frames (timer, animFrame ops, render) until more than
  1000 / limit ms passed since the last rendered one (strict >, on CABLES.now()). With 60 fps steps: limit 30 renders
  frames 1, 2, 4, 6, ...; 5 renders 1, 2, 12, 24, ...; 60 every frame. Engine::frame does the same (fps_limit is set
  by the MainLoop op inside its render, so frame 1 always renders). Feedback patches (sticker-design) depend on it. Live output (`play`) adds 1 ms slack (`fps_limit_slack_ms`): clocked frame
  times are exact multiples, and a limit equal to the output rate must not drop every other frame on a tie.
