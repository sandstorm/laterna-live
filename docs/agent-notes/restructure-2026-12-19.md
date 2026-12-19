# Restructuring Laterna Live: recommendations

Status: **agent draft, 2026-12-19, not reviewed by a human.** Nothing here is implemented.

Goal (owner, 2026-12-19): a person can dive into the code without an agent. Smaller modules with clear
interfaces and behaviour (Ousterhout's *A Philosophy of Software Design*; ports and adapters), so that it is
visible how the parts compose. This describes the target; the order at the end is a suggestion.
Scope: the Rust player and the docs. Not covered: the conformance TypeScript, `tools/`, the pages' JavaScript.

Basis: read `src/live/{mod,bus,pool,web,source}.rs` in large parts, `main.rs`, `output.rs`, the engine's and the
ops' outlines, all top-level docs. Not built, not run. Git is not readable in this session, so nothing is
committed and history was not looked at.

## Decided by the owner (2026-12-19)

- Crate names are `laterna-<group>-<what>`, flat in `crates/`, no subfolders: the name shows the group.
- The centre is `laterna-core`. Today's `laterna-core` is first renamed to `laterna-core-tmp`, then emptied.
- Persistence is an adapter (`store` group).
- Pure, independent algorithms get the `algo` group and are extracted: beat, spectrum, frametime, keyframes
  (canvas-text when text is touched next).

Everything else in this file is still a recommendation.

## Summary

1. **Make the dependency direction a compiler rule.** Split the `laterna` package (18,500 lines in one crate behind
   one `live` feature) into a switcher core without I/O and adapters around it, in named groups: `algo`, `base`, `content`, `core`, `store`, `io`, `control`.
   `Cargo.toml` then is the architecture diagram.
2. **One way in, one way out.** Every surface (page, APC, keyboard, script, editor) sends one `Command` type and
   reads one published `Snapshot`. Today there are four ways in and three polling loops through locks.
3. **Split the three objects that know everything**: `Bus` (about 80 fields), `Pool` (20 locks, 52 public methods),
   `live::App`.
4. **One CLI: the show.** `play`, `mix` and the terminal wizard go; `render`, `bench`, `list-ops` move to a
   development binary.
5. **Name one thing with one word.** "bus" and "ME", "DSK" and "key", "patch" for a shader: see the table.
6. **Docs: a folder says who vouches for a text.** `docs/` is curated by a person, `docs/agent-notes/` is not.
7. **Metal: no switch.** ANGLE already runs on Metal. Mixing is possible at IOSurface borders and worth it in two
   places at most, after measuring.

## What is there today

| Part | Lines | State |
|---|---|---|
| `crates/laterna-cables` | about 39,700 (ops 32,500) | clear trait (`Op`), files cut by history, not by cables namespace |
| `src/live` | about 12,400 | the switcher; everything reaches everything through `Arc<Pool>` and `Arc<Shared>` |
| `src/*.rs`, `src/editor` | about 6,100 | outputs, `play`, wizard, CLI, probes, side by side in one folder |
| `crates/laterna-core` | about 2,500 | GL, `Content`, media, mixer, packing |
| `crates/laterna-isf`, `-shadertoy` | about 1,000 | small and clear |

What is good and should stay: the module comments (`//!`) say what a file is for and why, in plain words; the
`Content` and `Output` traits are narrow; a source renders on its own thread and fails alone; test names are
sentences. The restructuring keeps these and makes the rest match them.

What makes it hard to read:

- **No visible border between the frame loop and everything else.** `src/live` holds the show clock and the PIN
  cookie in one flat folder of 22 files. Which code runs 50 times a second on a GPU thread, and which runs when
  somebody clicks, can only be found by reading.
- **`Bus`** (`live/bus.rs:625`) holds program and preview, key layers, loading, outputs and their retry, the
  output window, display link and swap delay, pacing, crash counters, drop statistics, GPU timers, automix and the
  multiview copy. Its file has 2,635 lines.
- **`Pool`** (`live/pool.rs:160`) is the patch list, `layout.json`, control values, presets, beat animations, hues,
  the registry of running sources, cost statistics, the image library, a file-stat cache, the SEL patch, the layer
  per ME, and the owner of the beat. The frame loop and the web page use the same object; the layout is one
  `serde_json::Value` behind a mutex that 22 places lock.
- **Four ways in.** (a) `Action` → `WebAct` tuple → `App::act_on` → `Cmd::Act` / `Cmd::ActOn` → `Bus::act`;
  (b) the page's `message` calls twelve `Pool` methods directly (`live/web.rs:475`); (c) `Switches` holds
  `want_windows`, `want_fps`, `restart` as mailboxes the UI thread polls; (d) `Cmd::Route` with an answer channel.
  `Action` has 35 variants that mix ME operations (`Cut`), app operations (`Quit`, `OnTop`, `Snap`) and cursor
  moves (`Up`), and names a patch by index or by id depending on the path (`Action::with_index`).
- **Adapters depend on each other.** The APC sends `web::WebAct`; the wizard uses `web::Shared`; `measure` calls
  `web::load`; `web.rs` uses `editor::header` and `editor::query` 26 times; the outputs are built in `main.rs`
  (`bus_outputs`, with five `cfg` blocks) and handed in as a function pointer.
- **`live::App::step`** (`live/mod.rs:996`, 230 lines) reads commands, runs the demo script, saves the layout,
  routes editor events, draws the multiview with scissor rectangles and presents it.
- **Two frame loops and two ways to open outputs**: `play` (`window.rs`, `play_headless`, `live_outputs`) and the
  switcher (`bus.rs`, `bus_outputs`).
- **Lifecycle by hand.** `App` has an `Option` per background thread (clock, APC, beat listener, thumbnails,
  watchdog); `Bus::run` ends with a list of deletes in the right order.

## Principles

1. **Hot path and management are different places.** Hot: what runs per frame on a GPU thread (clock, sources,
   ME, outputs). Management: everything a person or a file triggers (web, controller, editor, wizard, persistence,
   thumbnails). The folder or crate says which one a file is. The hot path takes no lock that management code can
   hold while it does I/O.
2. **Ports and adapters.** The switcher core defines the traits it needs (content, outputs, storage) and the
   types it offers (commands, snapshot). It depends on no adapter. An adapter depends on the core and on nothing
   beside it. The binary wires them.
3. **Deep modules.** A module is worth having when its interface is much smaller than what it hides. `slots.rs`
   is the model: 131 lines, two calls, and the fence protocol stays inside. A crate with ten `pub fn`s that only
   forward is worse than a file.
4. **Configuration is immutable while it runs** (Caddy's module model). `show.json` → a validated `ShowConfig` →
   a running `Switcher`. What changes the structure (MEs, sizes, keys) builds a new one; the code already
   restarts for that (`mes.rs`). What is meant to change live (routing, values, brightness) is a command.
5. **Parts with a life have one lifecycle.** An output, a control surface, a background worker: `start` gives a
   guard, dropping it stops and joins. The app holds a list and drops it in reverse order.

## Target: crates

The name says the group: `laterna-<group>-<what>`. The crates lie flat in `crates/`; sorted by name, the groups
stand together, so no subfolders are needed. A crate may only depend on groups above it in this list (the
adapters: only on `core` and `base`, never on each other):

| Group | What belongs in it | Rule |
|---|---|---|
| `algo` | pure and independent algorithms: values in, values out | depends on nothing of ours, not on another `algo` crate either; no threads, I/O, GL or global state |
| `base` | what any audio / video program would need; knows nothing of shows | depends on nothing of ours |
| `content` | what can be on a screen: the port (`Content`) and one crate per kind | depends on `base` |
| `core` | the switcher itself: the domain, no devices, no network, no files | depends on `algo`, `base`, `content` (the port only) |
| `store` | where a show is kept | adapter: implements `core`'s `Store` port |
| `io` | pictures and sound in and out through devices | adapter: implements `core`'s `Output` port |
| `control` | how people operate it | adapter: sends `Command`, reads `Snapshot` |

```
player/
  crates/
    laterna-algo-beat           tempo and bar from sound: the detector and the beat network. Pure: samples in,
                                (bpm, phase, levels) out. No thread, no device.
    laterna-algo-spectrum       the Web Audio analyser's maths as Chrome does them
    laterna-algo-frametime      even animation time, per-second frame statistics, why a frame dropped
    laterna-algo-keyframes      cables' keyframes and easings
    laterna-base-gl             EGL + GLES3 by dlopen, contexts, share groups, GL turns. The only GL `unsafe`.
    laterna-base-media          image, png, audio capture, video decoding (feature `video`).
    laterna-content             the port: the Content trait and Param. Tiny.
    laterna-content-cables      cables.gl in Rust: engine, ops, shaders        (today laterna-cables)
    laterna-content-isf         ISF shaders                                    (today laterna-isf)
    laterna-content-shadertoy   Shadertoy, on laterna-content-isf              (today laterna-shadertoy)
    laterna-core                the centre. The running show: show clock, scene threads, MEs, keys, transitions,
                                feeds, routing, mixer, values that follow the beat. Its types: ShowConfig, ShowState,
                                Scene. Ports: ContentLoader, Output, Store. API: Command in, Snapshot out.
    laterna-store-folder        a show as a folder: reads and checks show.json, finds the scenes, loads and saves
                                the state (today layout.json), atomically, on its own thread.
    laterna-io-decklink         DeckLink output, its shim and vendored headers, the wizard's logic
    laterna-io-syphon           Syphon server and client, its shim and vendored core
    laterna-control-web         control page, outputs page, WebSocket, PIN; the pages as files
    laterna-control-apc         APC Mini MK2
    laterna-control-editor      backend for the cables editor in the browser (see below)
  src/                            the `laterna` binary: CLI, winit windows, multiview, wiring. Small.
  dev/laterna-render              development binary: render, bench, list-ops (conformance, thumbnails, stills)
```

```
     control-web  control-apc  control-editor      store-folder      io-decklink  io-syphon
           └───────────┼─────────────┘                   │                 └─────┬────┘
               Command / Snapshot                    Store port             Output port
                       └────────────────────►   laterna-core   ◄─────────────────┘
                                                 │          │
                                  content (port) ◄── content-cables, -isf, -shadertoy
                                                 │
                                    base-gl   base-media   algo-*

     laterna (binary) depends on all of them and wires them; nothing depends on it.
```

**The name `laterna-core` changes its meaning.** Today it is "what everything shares": GL, the `Content` trait,
image, audio and video decoding, the mixer, packing for cards. In the target it is the centre in the sense of
ports and adapters: the switcher, which every adapter depends on and which depends on none. So that the word
never means two things at once, the first move is a rename: **today's `laterna-core` → `laterna-core-tmp`**. It is
then emptied (GL and packing → `base-gl`; image, png, audio, video → `base-media`; `Content` → `content`; the
mixer → the new `laterna-core`) and deleted. A name like "core" attracts whatever is "somehow shared", which is how
the old one came about; the new crate's README starts with what does not belong in it: no file access, no
sockets, no device, nothing a content crate needs.

**Persistence is an adapter (`laterna-store-folder`).** The data types of a show (`ShowConfig` from `show.json`;
`ShowState` with order, visibility, control values, presets, layers, brightness; `Scene`) belong to `laterna-core`:
they are what the switcher works with. Reading and writing them is not: `store-folder` implements the `Store`
port for a folder on disk, and is the only place that knows file names, the old `layout.json` versions and how to
write atomically. Tests of the core use a store in memory.

**Pure algorithms: the `algo` group.** Its rule can be checked, which keeps it from becoming a second "util":
a crate in `algo` has **no threads, no files, no sockets, no devices, no GL, no global state, no clock of its own**.
Values in, values out; time comes in as an argument. It is **independent**: it depends on no other crate of ours
(not `base`, not another `algo` crate) and knows no type of the switcher, so it could be published and used
elsewhere as it is, and its
tests need no GPU and no hardware.

Candidates for `algo`, judged by their imports and outlines (not every one read line by line):

| Crate | From | Lines | What it is | Verdict |
|---|---|---|---|---|
| `laterna-algo-beat` | `live/beat.rs` (`Detector`, `Tempo`, `Grid`), `live/beat_net.rs` | about 450 | tempo, bar and band levels from samples | **yes**; heavy dependencies (`rten`, `rubato`, `rustfft`) leave the switcher |
| `laterna-algo-spectrum` | `core/audio.rs` (`Analyser`, `AudioNode`, from line 365) | about 190 | the Web Audio AnalyserNode as Chrome computes it: Blackman window, FFT, smoothing, decibels to bytes | **yes**; `base-media`'s audio is then only capture (cpal), and the maths can be tested against Chrome's numbers without a device |
| `laterna-algo-frametime` | `steady.rs`, `timing.rs` (`Stats`, `Drops`, `Load`, `Cost`), `SwapDelay` from `bus.rs` | about 550 | even animation time from uneven frame moments; per-second statistics over a frame's stages; why a frame dropped | **yes**; no imports of ours today. `Lap` reads the clock and stays in the core; the rest takes times as numbers |
| `laterna-algo-keyframes` | `cables/anim.rs` | 536 | cables' keyframe animation: 28 easings, loops, the cubic spline sampled as cables does | **likely**; imports only `serde_json`. Its semantics are cables', so `content-cables` stays its only user: the gain is a border, not reuse |
| `laterna-algo-canvas-text` | `cables/fonts.rs` (metrics), layout parts of `ops/text.rs` | to be cut out | Chrome's canvas text: `top` baseline, font bounding box, advances, pixel-snapped origins, wrapping | **later**; the most hard-won knowledge in the crate, but today mixed with the font index (files) and the ops. Worth it when text is touched next |

Stay where they are (pure, but small or tied to one owner):

- in `laterna-core` as modules: `automix.rs` (186 lines; imports nothing), `hue.rs` (130), `layers.rs` (112),
  `route.rs` (219), the retry timing of `reopen.rs`, the value curves of `beat.rs` (`Anim`), key and transition
  state (`Dsk::step`). A crate for each would be all interface and no depth;
- with their adapter: `pixelfont.rs` (80 lines, test images), `editor/layout.rs` (133, op positions) with
  `control-editor`, `isf/doc.rs` and `isf/glsl.rs` (the ISF header and its GLSL prelude) with `content-isf`,
  `glm.rs` (174, the gl-matrix port: its operation order is part of conformance), the MathExpression parser
  (`ops/math.rs:707`) and the Oklab gradient (`ops/gradienttex.rs`) with `content-cables`, the wizard's question
  logic with `io-decklink`.

What this buys inside `laterna-core`: the pure modules take values and return values, so the frame loop reads as
"ask the pure part what to do, then do it" (automix already works this way: it only says when, the ME acts).
Worth extending to transitions and key state (`Dsk::step`), which are pure today but live inside `bus.rs`.

**What is `laterna-control-editor`?** Today's `src/editor`: the HTTP backend that lets cables' own editor UI
(cables_ui, in an iframe) open and save the `patch.json` files of the show folder, with the op catalogue and op
code it asks for. To the switcher it is a control surface like the others: it sends "this scene was saved" and
"this port has this value now" (today `editor::Event`) as commands. It knows cables' file format but not the
engine, so it does not depend on `content-cables` (today it gets the list of native ops handed in). If it should
sit with cables by name, the alternative is `laterna-content-cables-editor`; I would keep groups by role.

Why crates and not only folders: a `use` across a border then needs a line in `Cargo.toml`, so a shortcut such as
`apc → web::WebAct` cannot come back unnoticed. Side effects: `midir`, `tiny_http`, `rten`, `ratatui`, `cpal` and
FFmpeg each belong to one crate; conformance builds no longer compile the switcher; crates build in parallel.

Where not to split further: the ops stay one crate (they share the engine and are registered together), and the
mixer and packing are too small for crates of their own. The output windows (winit) stay in the binary: the
event loop belongs to the main thread.

## Target: the switcher core

### Command in, snapshot out

```rust
pub struct Switcher { /* threads, clock, MEs */ }

impl Switcher {
    pub fn start(config: ShowConfig, ports: Ports) -> Result<Switcher, Error>;
    pub fn handle(&self) -> Handle;              // Clone + Send, for every adapter
}
impl Handle {
    pub fn send(&self, c: Command);              // never blocks
    pub fn snapshot(&self) -> Arc<Snapshot>;     // lock-free read of the last published state
}

pub enum Command {
    Me(MeId, MeCommand),          // Cue(PatchId), Program(PatchId), Cut, Auto, Ftb, Key(k, KeyCommand), Brightness, Automix
    Values(PatchId, ValueCommand),// Set, Preset store/recall, Reset, Randomize, Follow (beat / audio)
    Outputs(OutputCommand),       // Route, Identify, Retry, ShowFps
    Show(ShowCommand),            // Rescan, PatchSaved, Layout, Beat settings, Select(PatchId)
}
```

- A patch is always a `PatchId` (today's id string as a newtype). The index variants and `with_index` go.
- What only the window shell does (`Quit`, `OnTop`, `Fullscreen`, `Snap`, cursor `Up` / `Down`) is not a switcher
  command. It stays in the binary.
- `Snapshot` is today's `BusView` per ME plus the show state the page needs, published by the owner when
  something changed (`arc-swap`). The page, the APC, the multiview and `measure` read it. This removes the three
  polling loops through locks (REVIEW A8) and the JSON rebuilt per page.
- Each adapter turns its own input into `Command`s and the `Snapshot` into its own output: JSON for the page,
  LEDs for the APC. `parse_action` stays in the web crate, pad numbers in the APC crate.

### Ports

```rust
pub trait Output { present, close, frame_rate, size }             // as today (output.rs)
pub trait OutputFactory { fn open(&self, routes: &[Route]) -> Result<Vec<Box<dyn Output>>, OutputError>; }
pub trait ContentLoader { fn kinds(&self, dir: &Path) -> Option<ContentFile>;
                          fn load(&self, ctx: &Context, file: &Path) -> Result<Box<dyn Content>, String>; }
pub trait Store { fn load(&self) -> ShowState; fn save(&self, s: &ShowState); }   // atomic, off the frame loop
```

`OutputError` says what the ME may do: retry, reopen, give up (REVIEW A5). With a `ContentLoader` the core does
not know cables; tests pass a loader that returns a fake content, so `CrashTest`, `StuckTest` and `TimesTest`
(`live/source.rs:645`) leave the production file and become one `testing` module.

### Inside the core: what `Bus` becomes

```
me/
  mod.rs        Me::frame: pace → commands → program → keys → compose → present → publish. Reads as a list.
  pacing.rs     show clock tick, frame rate, display link, swap delay, missed refreshes
  program.rs    PGM, PVW, AUTO / CUT / FTB, restart on take (`Fresh`), loading, reload after a save
  keys.rs       key layers (`Dsk`), tie, out animation
  feeds.rs      feed targets, compose, dim
  outputs.rs    routed outputs, down list, reopen, identify, the output window
  health.rs     crashes, drops and their cause, stage times, GPU timers
  automix.rs    as today
source/         a patch on its thread: mod.rs (handle), thread.rs (the loop, today one 290-line fn), slots.rs
clock.rs  route.rs  mixer.rs
```

Each of these is a struct with a handful of methods and its own tests. `Bus` today is the struct every one of
them is spread across.

### What `Pool` becomes

| New | Crate | Holds | Used by |
|---|---|---|---|
| `Catalog` | core (type), store-folder (scan) | groups, entries, rescan, key-by-name | everyone, read-only (`Arc<Vec<Entry>>` as today) |
| `ShowState` | core (type), store-folder (files) | typed: order, visibility, restart, caps, scales, values, presets, follow settings, brightness, last on air, layers, SEL | owned by one store thread; changed by commands; saved by it |
| `SourceRegistry` | core | running sources by key, sharing between MEs | MEs only |
| `Costs` | core | last second's cost per patch | written by MEs, part of the snapshot |
| `ImageLibrary` | web | choices, uploads, thumbnails, the file-stat cache | page only |

`ShowState` as serde structs replaces the `Value` walks, `clean_layout`, `caps_of` / `scales_of` mirrors and the
`is_object()` repairs (REVIEW A4). An ME gets what it needs per frame (cap, scale, restart, brightness) as a
small `Arc` that is swapped when the state changes, so the frame loop takes no lock on it. One owner saves
(REVIEW A9).

### The binary

```
src/
  main.rs        CLI (clap), builds ShowConfig, wires adapters, runs the shell
  shell.rs       winit: the multiview window and the output windows, keys → Command or shell action
  multiview.rs   draws the multiview from a Snapshot and the MEs' frames (today inline in App::step)
  displays.rs    display modes, refresh rates (today display.rs + parts of live/mod.rs)
  measure.rs     `laterna measure`: drives a Switcher through Commands, reads Snapshots
```

## CLI

What the commands do today, and who calls them:

| Command | What it does | Called by | Recommendation |
|---|---|---|---|
| `live` | the switcher | owner, `player:play`, `player:measure` | **the program**: `laterna <show dir>` |
| `live --measure` | every patch on air in turn, a table | `player:measure` | `laterna measure <show>`, built on Command / Snapshot |
| `live --demo <script>`, `--snap`, `--seconds`, `--no-window` | scripted test runs | tests, the agent | keep as a hidden test group; the script parser becomes a small adapter that sends Commands |
| `play` | one patch in a window, `--watch`, `--control` (browser bridge), own outputs | `mise r play`, `play:url`, `bridge:serve`, `live-demo` | **remove.** A folder with one patch is a show; second frame loop and second output code go (`window.rs` App, `play_headless`, `live_outputs`, `steady` use in `play`) |
| `play --control` | browser page sets ports over a WebSocket (`control.rs`, `bridge/`) | `bridge:serve` | remove if the editor's live value edits (`editor::Event::Value`) cover it. **Owner to confirm.** |
| `render` | frames of a patch as PNG, protocol clock | conformance, `shots.rs` (thumbnails, as a subprocess **during a show**), tutorial stills, ProRes | move to `laterna-render` |
| `bench`, `list-ops` | frame times; ported ops as JSON | conformance, `corpus-ops` | move to `laterna-render` |
| `mix` | cross-dissolve of two patches to PNG | `conformance/mixer.ts` only | remove; the check (A·(1−t)+B·t) becomes a `cargo test` on the mixer. `laterna-cables/src/mix.rs` goes too |
| `decklink-setup` (terminal) | the wizard with ratatui | `decklink:setup` | remove the terminal UI, keep the logic for the Outputs page. `ratatui` leaves the tree |
| `decklink-list`, `decklink-specs`, `syphon-list`, `audio-list` | what is connected | mise tasks, shell completion | one `laterna devices` |
| `gpu-probe`, `syphon-grab` | diagnostics | mise tasks | `cargo` examples in the crate they test (`laterna-base-gl`, `laterna-io-syphon`) |
| `decode-image` | decode a file to PNG | nobody | delete |

Result: `laterna <show>`, `laterna measure <show>`, `laterna devices`. `laterna-render` sits next to the binary
(the thumbnail maker starts it) and links only content crates, so the conformance loop builds faster.

Before removing `play`, check that the switcher covers what it is used for: a single `patch.json` given as a
file, reload on save without the editor (`--watch`; the pool already keys sources by save time, but only shader
folders are polled), and one output without a `show.json`.

The flag parser (`flags`, `flag`, `KNOWN_FLAGS`, 60 lines plus a list to keep in step by hand) becomes one
`clap` struct per command. The 60-line bash in `mise.toml` that maps `usage_*` variables back to flags goes with
`play`.

## Crates that help

| Crate | Replaces | Gain |
|---|---|---|
| `clap` (derive) | hand-rolled flags and `KNOWN_FLAGS` | help text, typed values, unknown flags rejected for free |
| `serde` derive (already in the tree) | 343 `json!` and `Value` walks in `live/` and `editor/` | `show.json`, `layout.json` and the page's messages as types: the format is readable in one place |
| `thiserror` (already in the lock file) | `Result<_, String>` at the ports | an `OutputError` the ME can act on |
| `arc-swap` | `Arc<Mutex<BusView>>` and the layout mutex on the read side | snapshot reads without locks |
| `parking_lot` (already in the lock file) | 187 `lock().unwrap()` | no poisoning: a panic in one thread no longer makes the next locker panic |
| `log` + a ring-buffer logger | `Log = Arc<Mutex<VecDeque<String>>>`, `say`, `tag`, `prefix` passed through constructors | levels, the module as the source; one logger feeds terminal, file and page |
| `base64` | `base64_decode` in `editor/mod.rs` | less own code |
| `tempfile` (`persist`) or `atomic-write-file` | `write_json`, the editor's write + rename | one atomic write |
| `notify` | polled save times (`changed_shaders`, `Watch`) | optional; polling twice a second works and is simple |
| `glow` | the hand-written function table in `gl.rs` | optional and uncertain: calls stay `unsafe`, and EGL by dlopen stays ours. Only worth it if `gl.rs` gets safe wrappers anyway |

Tools, no dependency: `cargo modules` or `cargo depgraph` to draw the crate graph into the docs; clippy's
`too_many_lines` and `too_many_arguments` with thresholds in `clippy.toml` as a guard (there are seven
`#[allow(clippy::too_many_arguments)]` today, e.g. on `Bus::new`).

Not recommended: `inventory` / `linkme` for op registration (hidden control flow; a `register(&mut Registry)`
per module is as short and can be read), an async web stack (`axum` + `tokio`) for two pages on a LAN.

## laterna-content-cables (today laterna-cables)

- **Files by cables namespace.** Today `logic.rs` holds ops from seven namespaces, `mathx.rs` is "more math",
  `gl2.rs` and `legacy.rs` are named after porting rounds. Target: `ops/math/`, `ops/array/`, `ops/trigger/`,
  `ops/vars/`, `ops/gl/{meshes,materials,image_compose,texture_effects,…}`, so `Ops.Gl.ImageCompose.Blur` is
  found from its name. Files of at most a few hundred lines.
- **Registration next to the op.** Each module has `pub fn register(r: &mut Registry)`; `ops/mod.rs` (637 lines,
  450 inserts) becomes a list of modules.
- **Ports declared once** (ZIG-ANALYSIS, point 1): the struct and the constructor name every port today.
- **Split `cgl.rs`** (1,432 lines) into shader, mesh and state stacks; `gltf_load.rs` (2,074) by concern.
- **Remove `#![allow(dead_code)]`** from the crate and the binary: dead code hides what is used.
- **`with_op` and re-entrancy** (REVIEW A2, S4): decide and write down.
- `use laterna_core::{gl, …}` "under their old paths" goes with the new crate names.

All of these are moves; the conformance references check them without a new reference run.

## Naming

One word per thing, and the word the operator sees.

| Today | Problem | Suggestion |
|---|---|---|
| `Bus`, `BusSpec`, `BusView`, `BusHandle`, "active bus", JSON `"buses"` next to `MeConfig`, `mes.rs`, show.json `"mes"` | two words for one thing | **ME** everywhere: `Me`, `MeConfig`, `MeView`, `"mes"` |
| `Dsk`, `DskView`, `Action::Dsk*`, feed `dsk1` next to show.json `"keys"`, page "KEY" | two words | **Key**: `KeyLayer`, `key1` (accept `dsk1` when reading) |
| "patch" for anything in the pool, `Entry.patch` (may be an ISF file), `live/source.rs` `Source`, top-level `sources.rs`, `Content` | four words, overlapping | **Scene** = an entry of the show (what the operator cues); **Content** = what renders it; **patch** only for cables. `Entry` → `Scene`, `Source` → `RunningScene` or `SceneThread`, `sources.rs` → `content_kinds.rs` |
| `Pool` | says nothing about its five jobs | gone after the split (`Catalog`, `ShowState`, `SourceRegistry`) |
| `layout.json`, `Pool::layout` | holds values, presets, beat settings, last on air; and `editor/layout.rs` lays out ops | `state.json` / `ShowState` (read the old file name); `editor/layout.rs` → `op_positions.rs` |
| `Action`, `Cmd`, `WebAct` (also sent by the APC) | three layers of one idea | `Command` |
| `Switches` | toggles plus request mailboxes | gone: toggles into the snapshot, requests become commands |
| `web::Shared`, `source::Shared`, `source::State`, `beat::State`, `live::App`, `window::App`, two `Running` | generic names, several times | name what it is: `WebContext`, `SourceState`, `Shell` |
| "slot": frame slots (`slots.rs`), preset slots, layer `"slots"` | three meanings | `FrameRing` / frame; preset; column |
| `Snap` (APC snapshot), `Action::Snap` (multiview PNG), `shots.rs` (thumbnails) | near-synonyms | `Snapshot`; `MultiviewCapture`; `thumbnails.rs` |
| `timing::Window` (a second of statistics) next to winit `Window`, `OutputWindow`, `OutWin`, `OutSurface` | "window" twice | `timing::Second` or `Period` |
| `beat::Anim`, `"anims"` next to cables' `anim.rs` (keyframes) | two animations | `Follow` (the page says "follows the beat") |
| `Headless` (also `Headless::for_windows`) | not headless | `Context` |
| `control.rs` (`play --control`) next to `control.html` (the switcher's page) | unrelated | goes with `play`; else `port_bridge.rs` |
| `setup.rs`, `decklink_setup.rs`, the page's "setup" mode, `mes.rs` | three setups | `decklink_wizard`; `me_config` |
| `window.rs` | is the `play` command plus window helpers | helpers into `shell.rs` |
| `mix.rs`, `mixer.rs`, `automix.rs`, `laterna mix` | | `mixer` stays, `mix` goes |
| `Fresh`, `Taken`, `Looked`, `Cap`, `Scale`, `held`, `note`, `say`, `tag` | short words that need their comment | `RestartCopy`, `Cached`, `FrameRateCap`, `RenderScale`, `load_note`, `log` |
| ops files `mathx`, `arraysx`, `gl2`, `legacy`, `patchops`, `values`, `logic` | named after porting rounds | cables namespaces (above) |
| `player/`, cookie `cnpin` | from "cables native player" | `player/` may stay (it is in many paths); the cookie costs one re-login to rename |

## Metal

**Should anything switch to Metal? No.**

- On macOS the GL calls already run on Metal: ANGLE translates GLES3 to Metal. A native Metal renderer would
  not use a different GPU path, it would remove a translation layer whose cost has not been measured as a problem.
- The content is GLSL ES: cables' shaders unchanged, ISF, Shadertoy. Conformance compares against WebGL in
  Chrome, which itself runs on ANGLE. Leaving GL for content means a shader translator and a second set of
  references.
- Linux is a target. Metal code is macOS only, so everything switched exists twice.

**Can GL and Metal be mixed? Yes, at IOSurface borders.** The Syphon output already does it: ANGLE wraps an
IOSurface as a pbuffer (`EGL_ANGLE_iosurface_client_buffer`, `syphon.rs`). The same surface can be a Metal
texture. ANGLE also has extensions to get its Metal device and to wrap a Metal texture
(`EGL_ANGLE_device_metal`, `EGL_ANGLE_metal_texture_client_buffer`); whether the pinned ANGLE build exposes them
has to be checked, I did not.

Where mixing could pay, each only after a measurement on the show machine:

1. **Presenting the output windows.** HANDOFF describes the cost: a swap that waits for vsync holds ANGLE's lock
   and stalls every patch, worked around with `Link` and `SwapDelay`. Rendering the feed into an IOSurface and
   presenting it with a `CAMetalLayer` (or setting the surface as layer contents) on a thread that never touches
   ANGLE would remove the cause, not tune around it.
2. **Video decode.** VideoToolbox decodes into IOSurfaces; bound as GL textures they need no CPU copy (REVIEW P9
   lists two 8 MB copies per 1080p frame). FFmpeg can use VideoToolbox as hardware decoder.

Both are adapters behind existing interfaces (`Output` / window presenter, `video`), so they fit the structure
above without touching content. Not worth it: the mixer, packing for DeckLink, or any op in Metal.

## Docs

Today eight top-level files: README (for users, good), CLAUDE.md (rules for the agent), HANDOFF (decisions mixed
with history of a cloud VM), TODO (23 KB, done and open mixed), UI.md (state of three commits), REVIEW (dated,
partly done), ZIG-ANALYSIS (decided), PROJECTION_MAPPING_IDEA. A reader cannot tell which is current or who
stands behind it.

```
README.md                 what it is, how to run a show                               (curated)
CLAUDE.md                 rules for agents, pointers into docs/                       (curated, short)
docs/
  architecture.md         the map: crates, threads, Command / Snapshot, one diagram   (curated)
  development.md          build, test, conformance loop, porting an op                (curated)
  protocol.md             frame protocol, CLI contract of laterna-render              (curated)
  decisions/              one short file per decision: 0001-no-js-engine.md, 0007-zig-no.md, …   (curated)
  ideas/                  projection-mapping.md                                       (owner's, not agreed)
  agent-notes/            dated, written by agents, never updated: review-2026-12-16.md,
                          ui-2026-12-16.md, handoff-2026-12.md, restructure-2026-12-19.md
TODO.md                   open items only
crates/<name>/README.md   three parts: what it is for, what it hides, its public interface
```

- **The rule is the folder**: outside `agent-notes/` a person has read the text and stands behind it. An agent
  may propose changes there but marks them in the commit. This is the "manually curated" flag from the other
  project, without a field somebody has to maintain per file.
- `architecture.md` is short and written with the owner in one sitting (as planned for the other project):
  it is the document an agent cannot write alone, because it says what matters.
- HANDOFF's "Architecture decisions" become `decisions/` files; its VM history goes to `agent-notes/`.
  "Semantics that matter" from CLAUDE.md moves to `development.md`; CLAUDE.md points to it.
- The file-header usage text in `main.rs` goes: `clap` prints it.

## Suggested order

Each step can be merged alone; the conformance references and `cargo test` check the moves.

1. Docs into `docs/` with the folder rule; `architecture.md` describing the target. (No code.)
2. CLI: `clap`; `laterna-render` binary; remove `mix`, `decode-image`, the terminal wizard; then `play` after the
   three checks above.
3. Renames (ME, Key, Scene) while files move anyway, one rename per commit.
4. Rename today's `laterna-core` to `laterna-core-tmp`, then empty it: `base-gl`, `base-media`, `content`; `algo-beat`; the two `io` crates.
   Mostly moves.
5. `ShowState` typed, `Pool` split, `laterna-store-folder`.
6. `Command` and `Snapshot`; web, APC and editor behind them; then they become crates.
7. `Bus` → `me/`; `laterna-core` as a crate with a `ContentLoader`.
8. `laterna-content-cables`: ops by namespace, registration per module.

Steps 5 to 7 change behaviour under load (locks, who saves) and need a run on the show hardware each.

## Open questions

- Is `play --control` with `bridge/` still used, or do the editor's live edits replace it?
- May `layout.json` be renamed (`state.json`), reading the old name?
- "Scene" for a pool entry: the README uses "patch" for operators throughout. Rename in the UI too, or only in code?
- `player/` → another directory name, or leave it?
- Thumbnails start `render` as a subprocess. With `laterna-render` as a second binary the show needs two files
  next to each other. Acceptable, or keep a hidden `render` in the main binary?
