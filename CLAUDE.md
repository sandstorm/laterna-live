# CLAUDE.md — working on Laterna Live

Laterna Live (binary `laterna`, the switcher; `laterna-render` renders for conformance): native (Rust, no JS engine) live video and shader tool. It plays
cables.gl patches, ISF and Shadertoy shaders, and ships a conformance suite that compares it frame by frame
against the real cables runtime in headless Chrome. Read README.md (what exists), TODO.md (what's next),
docs/protocol.md (frame protocol + laterna-render's CLI contract), docs/ARCHITECTURE.md (how the Rust code is cut into modules and what changes next: a proposal of 2026-12-24 until the owner agreed). `docs/` is curated by a person; `docs/agent-notes/` holds dated notes written by agents, never updated (handoff-2026-12.md: decisions, history, gotchas; restructure-2026-12-19.md: the restructuring in progress). New agent write-ups go to `docs/agent-notes/`.

## Owner preferences (keep these)

- Maximum runtime performance: native ops in Rust, **no JavaScript engine** in the player, no Electron/web shell.
  The cables editor UI stays in the browser.
- **No Python.** Scripts/tooling are TypeScript run directly by Node 22 (type stripping, no npm packages), started via
  **mise tasks** (`mise.toml`). The one exception is the Web UI's build (owner 2026-12-19: "for these NPM loading is
  fine, simply ensure NPM stays small"): TypeScript, esbuild, ESLint, Vitest, htl, idiomorph as pinned devDependencies of
  `web-ui/`; the browser gets only the bundles, served from the binary.
- **CSS is readable, in BEM** (owner 2026-12-21): `block__element--modifier`, one declaration per line, a blank line between
  rules, no ids as selectors.
- **The Web UI is extensions** (owner 2026-12-21): a new feature is a folder in `web-ui/src/extensions/`, see `web-ui/README.md`. `Command` is
  only what goes to Rust; what the page does by name is an *action*. The show's state goes to the page in few parts, of the controls only
  the scenes that changed.
- **What interrupts the show asks first** (owner 2026-12-21): a change that restarts an ME or makes an output black says before what happens
  to whom, and who is on air (`confirmInterruption` in `web-ui/src/hosts/dialog/dialog.ts`). Nothing is sent before the answer.
- **Setup mode** (owner 2026-12-21): what changes the installation (routing, surfaces, the show's settings, test images) works only in it;
  scenes are set up on the fly. A new `Command` says in `Command::needs_setup` which it is; a screen has `needsSetup`.
- **A feature that is almost all in one place, with the rest of it in others, is a smell: stop and say so** (owner 2026-12-25). Whenever
  you find or are about to make one ("nearly all of it is in X, but also in Y and Z"), in Rust or the Web UI: name X, Y and Z and
  what lies in each, then wait for the owner's judgement. Do not go on with it, justify it in a comment or tidy it up unasked
  (docs/ARCHITECTURE.md, R1).
- **Before a restructuring, show the code** (owner 2026-12-25): the relevant code as it is now and as it would be after, both SHORT (the
  basic idea, a few lines each, not the whole diff). The owner decides on that; nothing is rebuilt before.
- **A rule twice, in Rust and in the page, only where the timing needs it** (owner 2026-12-25): switching live may be decided in
  both, so that the page shows it at once. For what is Setup the server decides alone, and the page shows its answer.
- **A move that makes the API wider is a red flag: say so, critically, and stop** (owner 2026-12-25). When code moved to its concept has to
  be handed more (arguments, fields, closures, a list of effects to carry out) or exports more than before: count both sides, show
  them, and wait for the owner's judgement. One place is worth nothing if everything is passed through to it (docs/ARCHITECTURE.md, R7).
- **The owner runs conformance, not the agent** (2026-12-19: "I need to render conformance, you cannot"). Never run
  `conformance/reference.ts`, `conformance/native.ts`, `mise r conformance*`, or bulk renders, whatever the output
  folder (the agent's shell only gets ANGLE's software renderer). Check changes with `cargo test`, `list-ops`; then
  name the conformance command for the owner to run, and read `out/report/results.json` once they have.
- Use Rust crates where they fit (don't hand-roll decoders/rasterizers). GL is loaded via dlopen (EGL + GLES3).
- Every new op gets a conformance case that runs in both runtimes (old JS and new native).
- Targets: macOS + Linux, fullscreen/HDMI output, Syphon, Blackmagic DeckLink (1ch fill, or 2ch fill+key),
  fill+key on two HDMI outputs, ProRes 4444 with alpha for BMD players. Mixer cross-dissolves between patches.

## Where the agent works

The owner runs conformance from the main checkout at any time, so it must never see a half-done change. The agent
edits in the git worktree `.worktrees/agent` (branch `agent`; `.deps` and `.corpus` are symlinks to the main
checkout's), commits there, and brings each completed unit into `main` with a fast-forward merge
(`git -C <main checkout> merge --ff-only agent`). Building and `cargo test` then happen in the main checkout. The agent never edits files in the main checkout directly.
If the worktree is missing: `git worktree add .worktrees/agent agent` (or `-b agent main`), then
`ln -s ../../.deps .deps && ln -s ../../.corpus .corpus` inside it.

## Commands

```sh
mise run deps                 # .deps/: cables, cables_dev, gl-matrix at pinned commits
mise run laterna:build         # cargo build --release in player/: laterna + laterna-render
player/target/release/laterna <show dir>   # the switcher; laterna measure <show>, laterna devices; --help
player/target/release/laterna-render render|bench|list-ops   # docs/protocol.md
mise r conformance --suite ops   # op cases only: reference (Chrome) + native + report  (the fast loop)
                              # --suite shaders: ISF / Shadertoy cases (conformance/shaders, reference page conformance/shader-ref)
mise run conformance          # op cases + corpus; steps: conformance:reference|native|report, --only <id>
mise run challenges:fetch     # cables.gl monthly challenge patches (pinned in corpus/challenges.json) -> .corpus/challenges;
                              #   --update re-pins the list from cables.gl; suite "challenges" (reference: current cables)
mise run bench                # JS vs native frame times (needs a GPU machine to mean anything)
mise run video:probe <clip>   # video decoding here: software / GPU copied / GPU zero-copy, ms per frame, a PNG each (owner, GPU)
node conformance/reference.ts --suite ops --only <case-id>   # one case, reference side
node conformance/native.ts    --suite ops --only <case-id>   # one case, native side
node conformance/report.ts    # → out/report/index.html + results.json
node tools/vendor-shaders.ts  # copy op shader attachments from .deps/cables into player/crates/laterna-source-cables/shaders (add op names in the list)
cd player && cargo test --release
mise r arch:report            # how deep and cohesive the modules are (docs/ARCHITECTURE.md section 9); -- <parts of names>, --concept <word>
mise r ui:check               # the Web UI's types, lint and tests; mise r ui:build: web-ui/dist/ (committed; laterna:build runs it)
mise r ui:types               # the Web UI's TypeScript types (web-ui/src/generated/) from the Rust types of its JSON (ts-rs; committed, cargo test checks)
CONF_DEBUG_EVAL='<js expr>' node conformance/reference.ts --only <id>   # print a JS value from the reference page after the last frame
CONF_TRACE_RANDOM=1 node conformance/reference.ts --only <id> --force   # Math.random draws by caller (reference); the player prints its counts per frame with the same variable
```

References are re-rendered only when their inputs change (case, pinned commits, Chrome, the assets the patch names, `HARNESS_VERSION` in
conformance/reference.ts). Editing harness code does not invalidate them; bump `HARNESS_VERSION` only when a harness
change alters the frames. The native step likewise skips cases whose inputs are unchanged (player binary, patch,
reference, size, frames, assets) and renders the rest in parallel (`--jobs n`, `--force`); the report re-compares only
frames whose reference or native PNG changed (hashes in results.json, `--force`).

Results: `out/report/results.json` (`cases[].verdict`, per-frame `ssim`, `badPixels`), images under `out/report/img/ops/<id>/`.

## Porting an op (the loop)

1. Read the JS source: `.deps/cables/src/ops/base/<ObjName>/<ObjName>.js` (+ `att_*` shader attachments).
2. Port 1:1 into a file of its own, named after the op (its versions together), in the folder of its namespace
   (`Ops.Math.Compare.Equals` → `player/crates/laterna-source-cables/src/ops/math/compare/equals.rs`; large namespaces
   have category folders: `Ops.Gl.ImageCompose.Blur` → `ops/gl/image_compose/filter/blur.rs`): create ports in the **same order and names** as the JS
   (`b.in_float("name", default)` …), defaults identical, `b.random()` where JS calls Math.random at construction.
   Logic in `changed` (onChange), `triggered` (onTriggered), `anim_frame` (onAnimFrame), `patch_loaded`.
3. Shaders: add the op to `tools/vendor-shaders.ts`, run it, `shader!("ops/<Op>/<file>")` (files under `player/crates/laterna-source-cables/shaders/`).
   `Shader::add_uniform` skips declarations already in the source; `toggle_define` for `#define`s.
4. Declare the file in its folder's `mod.rs` and register the op in that `register` fn.
5. Add a case in `conformance/cases/index.ts` (PatchBuilder: `p.op`, `p.link`, `p.animate` for keyframes;
   optional `frames: [...]`). Ask the owner to run conformance for that id; look at the images when SSIM < 1.
6. Update README status counts.

## Semantics that matter (learned the hard way)

- Port set fires `changed` only on change; arrays/textures always propagate. Links are created after values; creating
  a link pushes the out value. Hidden ports (`hidePort`) can't be linked.
- animFrame ops run in creation order and receive the **timeline time** (patch.timer), not wall clock.
- Timers (setTimeout/setInterval in op code): schedule with `e.timeout_due(delay_s)`, fire in `before_frame` once
  due, with `e.timer_now = Some(due)` around the callback (docs/protocol.md "Timers").
- Random: Math.random is an LCG seeded 1234567 in conformance renders; only op code draws from it (the reference page
  gives cables' uuids and random textures separate generators), so port `Math.random` calls 1:1 and model nothing internal. The switcher
  seeds from the clock (`--seed n` fixes it); the seed reaches a source in the `laterna_source::Env` it is loaded with.
- Time: the show clock counts frames at a `FrameRate` (50/1, 60000/1001); a source gets `f64` seconds computed from the
  frame number once per frame (laterna-render: frame k at `FrameTime(k, 60/1)`, bit for bit `k as f64 / 60.0`).
  Measurements (stage times, costs, drops) are `Duration`s; milliseconds only where they are shown.
- A display's mode changes only while no thread presents to a window on it (`Switcher::release_windows`, `OutputWindows::while_released`):
  else the main thread and the MEs or the multiview can wait for each other for ever.
- A picture gets onto an output only through `Gl::show_picture` (laterna-base-gl `picture.rs`): windows, DeckLink and Syphon, an ME's feeds and
  the multiview.
  An output with a section (`Route.section`: a turned rectangle of the ME's picture) gets one of its own size, cut in `outputs/sections.rs`
  (`Cutter`, laterna-base-gl `cut.rs`).
- Devices are opened once and kept, never opened to look what is there: DeckLink cards (`look_for_devices` in the shim, the driver says what
  comes and goes), the MIDI client (`Finder` in -control-apc). Opening every card every 2 s for the Routing page is the likely cause of
  the crash of 2026-12-21.
- What the show has to start again for is `Drastic` (laterna-core `show/routing/restart.rs`; `Restart`: the show, or only one ME). Only the server decides it:
  the page asks (`RouteRequest::Check`) or is answered `RouteAnswer::NeedsRestart`, and then everything edited waits for Apply.
- Pixels come back to the CPU only through `Gl::read_pixels` and `pack::Readback` (laterna-base-gl `read.rs`): a plain glReadPixels into memory or
  glMapBufferRange can hang every thread on ANGLE / Metal while another context has work it has not sent (the hangs of 2026-12-21).
- A shader compiling must not hold up the MEs: ask for a compile or link status only through `Gl::compiled` / `Gl::linked` (they wait until the driver
  is done), and a scene new to the process is drawn once in a context that shares nothing (laterna-switcher `source/rehearsal.rs`): its first
  draw blocks every context of the share group. Measured by laterna-base-gl `examples/compile-stall.rs`.
- Shader programs are cached by source; uniforms are re-sent when a program changes owner (`uniform_owner`).
  After `Mesh::new` reset `e.cgl.state.vao = 0`.
- Textures from images/canvas are uploaded flipped (UNPACK_FLIP_Y) unless the op sets flip; canvas uploads with
  unpackAlpha=true are premultiplied.
- Chrome canvas text: see fonts/ (`top_baseline`, `ascent_descent` in loaded_font.rs, pixel-snapped glyph origins in text.rs).

## Repo state notes

- `player/Cargo.lock` is committed. `mise run deps` also pins Chrome for Testing (reference browser) and, on macOS,
  ANGLE (`.deps/angle`); `laterna:build` copies ANGLE next to the binary, where laterna-base-gl looks first.
- `out/` holds generated references/reports (not needed; regenerate).
- The original shaders in `player/crates/laterna-source-cables/shaders/` are copied unchanged from cables (MIT).
- `player/` is a Cargo workspace. Crates are `laterna-<group>-<what>`, flat in `player/crates/`, each with a README
  (the shape of laterna-algo-audio-levels': core idea, input, output, an example). A crate depends only on groups above it:
  - `algo` (pure, values in and out, no crate of ours): `-algo-audio-levels` (band levels and hits),
    `-algo-audio-beat` (tempo and bar: the beat network, `Tempo`, `Grid`), `-algo-audio-spectrum` (Chrome's
    AnalyserNode maths), `-algo-frametime` (`FrameRate` and `FrameTime`: exact frame rates and moments, `FrameRate::refreshes`: a display's refreshes per frame; Steady, frame statistics in `Duration`s, SwapDelay), `-algo-keyframes` (cables' Anim,
    easings, Timer), `-algo-camera` (the 3D looks' camera standard v1: the eight cam values, the ray, the smooth spline through keys);
  - `base`: `-base-gl` (EGL + GLES3 by dlopen, `OffscreenGlContext`, share groups, GL turns, `RenderTarget`, `pack`),
    `-base-media` (image, png, pixelfont, audio input, video with feature `video`: FFmpeg via ffmpeg-next, planes
    to a YUV shader, GPU decoding live; `audio/`: spec, sink, input, device (cpal), registry, `sound_file` (symphonia), `speaker` (sound out); `video/`: reader, decode_thread,
    `hw/` (macos, linux), `gl/` (upload, bind, convert), `picture/`);
  - `source`: `laterna-source` (the `Source` trait, `Param` and its values `ParamValue`, `Env`: live or a render and the seed, handed to a source when it loads), `-source-cables` (cables.gl in Rust: engine, ops,
    shaders), `-source-isf`, `-source-shadertoy` (on -source-isf);
  - `show` (a concept of the show each, docs/ARCHITECTURE.md step 4; may use each other, `algo` and `source`): `-show-types` (what every part names things by: `ids`: `SceneId`, `MeId`, `MeName`, `DskId`, `BankId`, `PresetSlot`, `ControlName`;
    `time::ShowSeconds`, `controls` (`Values`, `Animation`, `Preset`), `colour` (`ColorWheel`), `hue` (a colour on one fader), `palette` (`Palette`: the colours an ME keeps), `sound` (`ChannelOutputs`, `linked_file`), `chance`),
    `-show-timeline` (`Timeline`: songs and tracks of clips, what they show at a moment; `TimelineEdit`, `TimelineCommand`, `TimelineView`; `running/`: `Timelines`, the valid version of each and its rules (locked while on program), `Transport`: its position on the show clock, `PlayingTimelines`: what the threads read; `TimelineStore`: the port they are kept through, `testing::MemoryTimelines`),
    `-show-music` (the show's one music player: `playlist/`: `Playlist`, what is kept, and the `SoundOutputs` songs are heard on; `MusicCommand`, `MusicView`; `MusicFiles`: the port through which it knows its files; `running/`: `Music`, its rules, `PlayingMusic`: what the threads read),
    `-show-mixing` (the rules by which an ME mixes, no pictures: `MeCommand`, `DskCommand`; `settings/`: `TransitionRate`, `BarPosition`, `Brightness`, `Automix`; `MeOnAir`: what is kept of an ME; `running/`: `Transition` (AUTO, bar, FTB), `DskState`, `MeAutomix` (when to cue and take, and what); the ME's thread puts them together);
  - `core`: `laterna-core`, the centre, the show as data and its ports (no threads of its own, no GL calls, no
    files, sockets, devices or windows): `show/` (names nothing of `api/`; `config::ShowConfig`; `catalog::Catalog` of `Scene`s,
    `state::ShowState` of parts (`Arrangement`, `SceneLook`, `SceneControls`, laterna-show-mixing's `MeOnAir`) with its JSON, state.json v4 (control values typed: `ParamValue`, `Animation`) and `state::State` that owns it while the show runs (changed by a `SettingsCommand`; `keep_…`: what other parts decided), `banks`, `routing/` (which output shows what; `config` is built on it; imported from the folder, `show::routing::Route`, its files are private: `route` (a `Route`: a `Sink` and what it shows, `Shown`: an ME's feed or the multiview), `surface` (`Surface`: one feed of an ME to several outputs, each a `Section` of it; `normalized`: a route on one shows its feed), `decklink_spec` (`DeckLinkSpec`: device, mode, signal; text only at the edges), `output_window` (`OutputWindow`: a window is an output with an id), `restart` (`Drastic`, `Restart`), `me_edit` (`MeEdit`: an ME as a new routing asks for it, with `PictureSide`, `DskCount`; `check`: what an ME may be), `display`),
    `costs`), `api/` (`command::Command` in (`command/`: a file per target, all named `command::…`), scenes by `SceneId`, its JSON in `command_json` (`{"me": 0, "do": "cue", "scene": …}`); `InternalCommand`: what only the show's own parts send; `snapshot::Snapshot` out with its plain views
    (`me_view::MeView`, `BeatView`, …); `answer`: a command that has an answer carries a `RequestId`, its answer comes out in
    `Snapshot::answers`, the latest per kind; `wizard`: the DeckLink setup's question in the snapshot, `WizardView`;
    `handle::SwitcherHandle`: send never blocks, the snapshot is swapped whole; no reply channels), `ports/`
    (`SourceLoader`: scenes to `Source`; `OutputFactory` + `Output`, `OutputError`: retry, reopen, give up;
    `retire_on_thread`; `RenderJobs`: the renders Setup starts; `DisplayRefreshes`; `Store`: the state; `ConfigStore`: show.json; `Windows`: output windows,
    answered by `InternalCommand::WindowShown` / `Displays`), `testing/` (`MemoryStore`, `MemoryConfig`,
    `capture_log`). `laterna_core::FrameRate` is laterna-algo-frametime's. It uses laterna-base-gl only for the types in
    the ports' signatures;
    `laterna-switcher` (core + base + algo), the engine that plays a show: `switcher/` (`Switcher::start(Config,
    Catalog, Ports)`; `desk`: the one thread that carries out every `Command` and publishes the `Snapshot`, its parts `me_slot` (`MeSlot`:
    an ME, its frame rate), `show_clock` (`ShowClock`), `linked` (a timeline of several MEs is cued and taken on all of them), `operator` (`OperatorSettings`), `reported` (`Reported`: what the controllers, the main thread and a render last said); `commands`,
    `output_commands`, `windows`, `mes`, `publish`; `automix` (laterna-show-mixing's `MeAutomix` per ME: an operator that sees the ME's view and sends it commands; the ME does not know it); `routing`, `setup/` (the DeckLink wizard's run), `measure/` (`run`, `table`), `watchdog` (`Watchdog`: the
    loop's rounds, the main thread's frames, `WatchdogThread`)), `controls/`
    (the scenes' control values, presets, animations), `playing/` (what plays in time, below the sources: `Playing` of `beat/`; `songs/`: the sound files read on a thread, their waveforms, beat and levels by position; `ShowTime`: the show clock between its ticks), `sound/` (songs to the sound devices on a thread of its own: `player`, `playback`, `voice`, `drift`: follows the show clock; the monitor outputs: `scrub` (the editor's playhead like tape), `tape`; devices behind `Speakers`, a fake one in the tests; it gets `SoundReads`: readers of what it needs, as an ME gets `MeReads` and a track `TrackReads`), `clock` (the show clock), `frames/` (`frame_ring`: frames from one thread's GL context to others'; `me_frames`: an ME's frames for the multiview, the tiles' size), `source/` (a scene on
    its own thread: `SourceThread`, `renderer`, `registry`; `track`: a timeline's track as a `Source`, each clip a `SourceThread` of its own that live values do not reach), `me/` (one thread per ME: `frame_loop`,
    pacing, program, loading, act, `dsks`, `timeline_keys` (a timeline on program takes the DSKs it has tracks for), feeds, compose, `multiview_tiles` (the program and
    preview tiles the multiview reads), `present`, health (with `LastSecond`), drop_cause, warnings, the rules in time are laterna-show-mixing's), `multiview/` (the multiview's own thread, which sends to outputs as an ME does), `outputs/` (`Outputs`: what a thread sends out,
    with its `windows` and their `surface`s; `presenter`: a presenting thread as the switcher reaches it; `present`, `reroute`: a new routing, `retry` + `reopen`:
    failed outputs again, `routing`), `render/` (`mixer/`, `multiview`: the
    multiview picture from the frame rings and the snapshot, gpu_timer, `identify/` (`picture`)), `timing`, `testing/`
    (`sources`: a `TestLoader`: red, a control, a crash, a hang; `show`: a show of it; `outputs`: recording outputs). Its modules have an order without circles, in `lib.rs`: a module uses only those before it; `frames`, `me`, `multiview`, `outputs`, `render`, `timing` are private to the crate;
  - `store` (adapter, implements `Store`, `ConfigStore` and laterna-show-timeline's `TimelineStore`, depends only on laterna-core and `show`): `-store-folder` (`show_json/`:
    `ShowJson`, `parse`, `write`, `edit_mes`, `add_group`, `older`: files from before windows were outputs; `scan`: the scenes; `show_files`: the files' places, the shows beside, folders with scenes; `folder_store` + `state_file`:
    `<show>/state.json`; `folder_timelines`: `<group>/<name>/timeline.json`; both written on a thread of their own (`delayed_writer`) by `write_json`, in one step);
  - `io` (adapters, implement `Output`, depend only on laterna-core + base): `-io-decklink` (shim, vendored SDK headers, the
    wizard's logic), `-io-syphon` (`ffi.rs`: the shim; `server`, `client`, `bound_surface`; vendored Syphon core). The binary's features `decklink` / `syphon` turn them on.
  - `control` (adapters, send `Command`s and read the `Snapshot`, depend only on laterna-core + base / algo, never on
    laterna-switcher or each other): `-control-web` (serves the Web UI, which is `web-ui/`: one page, Live, Timelines, Setup (Scenes, Routing with its surfaces, Show); `core/`, `hosts/`, `extensions/`, see its README; compiled in from `web-ui/dist/`; the UI's JSON as Rust types,
    the page sends laterna-core's `Command`s and `RouteRequest` as JSON (`messages/`: only the render request, the replies and `ServerMessage`), `Snapshot` to `ui_state/` (`parts`: only what changed is sent, controls per changed scene), their TypeScript generated into `web-ui/src/generated/` by ts-rs
    (`typescript.rs`); `server` (the HTTP threads), `routes`, `web` (`Web`: what every request works with), `ask`
    (requests that wait for their answer), `socket` (the page's WebSocket), `pin`, `address`, `http`, `ui_files` (the
    compiled-in page and its bundle), `app` (manifest, icon), `images` (image choices and uploads), `songs` (sound files into a timeline's folder or the show's `music/`), `show_folder` (`ShowFolder`: what the server asks the binary about the disk), `pairing` (the QR code)), `-control-apc` (the APC Mini MK2: `device`, `layout/`, `pickup`),
    `-control-speed-editor` (the Resolve Speed Editor: keys and wheel to the snapshot, `spin`: the wheel's speed to degrees),
    `-control-editor` (the cables editor's file backend; the binary hands it the native op list),
    `-control-renders` (what the show renders of its own scenes, by laterna-render in a process of its own (`laterna_render`): `Thumbnails` (the worker; `shot`: a picture; `picture`), `Renders` (core's `RenderJobs`, what Setup → Show starts: thumbnails anew, `audio_gains/` (`measure`: tools/audio-strength.ts in Rust))).
  In `player/src` (wiring and the main thread, nothing that decides what the show does): `main.rs` (the modules and
  `main`), `cli.rs` (clap: the show's flags, `measure`, `devices`), `menu.rs` (macOS: "Open UI"), `window.rs`,
  `display/` (`mode`: modes and advice; macOS: `mac_modes` switching, `link`: the display link as `DisplayRefreshes`, `awake`), and three folders:
  - `wiring/` (the show put together from its parts): `run_switcher` (the show config from show.json
    or a folder, the switcher's `Config`, the shell started), `output_factory` (the `OutputFactory`: DeckLink and
    Syphon), `decklink` (device lists, the wizard for Setup), `devices` (`laterna devices`), `source_loader`
    (the three source crates as `SourceLoader`) with `source_kinds` (`SourceKinds`: what a folder holds; dev/laterna-render includes the same file), `show_folder` (a show folder's scenes as `Catalog`),
    `controllers` (the Web UI, editor, APC, Speed Editor, sound input, thumbnails and renders started beside the switcher, `Workers` dropped in
    reverse order), `setup_folder` (`SetupFolder`: the web crate's `ShowFolder`), `beat_listener` (the sound input for `Beat`);
  - `process/` (the process the show runs in): `supervisor/` (the process the operator starts runs the show as a child and starts it again after a crash, at most 3 times a minute: `rules`, `handover` (the show's folder and the crash report, in a temp folder), `signals`; LATERNA_NO_SUPERVISOR=1 for a debugger), `crash_report/` (a crash's signal, thread and stack to stderr, the log and the supervisor, from the signal handler; panics), `restart` (another
    number of MEs, a drastic routing or another show: start the process again, and back if it does not start), `stop` (Ctrl+C and `kill` end the show in order), `logger` (`fern`: stderr, the log file, the last lines for the Web UI), `terminal` (the banner), `paths` (~/.config/laterna);
  - `shell/`, below.
  In `player/src/shell` (parts, each with
  its own state): `state.rs` (`Shell`: `Phase::Waiting(Start)` → `Running(Live)` → `Closed`), `run.rs` (winit's event
  loop or the headless loop), `events.rs`, `live/` (`Live`: the running show, its `frame`; `start`, `window_events`),
  `keyboard.rs` + `keys.rs` (`Keyboard`: Ctrl, the keys' scene per ME, Q twice; `KeyAction`s → `Command`s),
  `output_windows/` (`OutputWindows`: the show's windows, of the MEs and the multiview, drawn into by the presenting threads; `port`:
  `OutputWindowsPort`, the switcher's `Windows` port; `open_window`, `display_mode`, `displays`), `screenshots.rs`
  (P, `--screenshots`), `quit.rs` (`Quit`: quit,
  relaunch, a test run's verdict).
  The `laterna` binary (windows, outputs, wiring) is `player/src`; `dev/laterna-render` (render,
  bench, list-ops) links only source + base. Diagnostics are cargo examples in the crate they test
  (`laterna-base-gl/examples/compile-stall.rs`, `laterna-source-cables/examples/gpu-probe.rs`, `laterna-io-syphon/examples/syphon-grab.rs`). `cargo test` in `player/`
  runs them all.
