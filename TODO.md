# TODO

Ordered by value for running real-world patches. Each op port = Rust op in `player/crates/laterna-source-cables/src/ops/` (module by namespace),
registration in that module's `register`, a case in `conformance/cases/index.ts`, then `mise r conformance --suite ops`.

## Switcher UX: what is next (2026-12-16)

The owner's notes up to today are built (docs/agent-notes/ui-2026-12-16.md). Suggested order; details in 3b and 3d.

To build:

1. [ ] **Show page:** audio, clock, MEs and groups in one place. The frame rate is on the Outputs page already; clock and groups
   are only in `show.json`.
2. [ ] **Cue list:** steps of PVW + preset + AUTO, one button to go on.
3. [ ] **Signal flow page:** MEs, feeds and outputs as a picture with live tally, edited in place; replaces the Outputs page.
4. [ ] **OSC in, with feedback** (tally, values) for Chataigne.
5. [ ] **Cross-feed:** an ME's program as a source of another ME.
6. [ ] **MIDI clock:** wanted at first, not chosen in the beat decisions of 2026-12-16; ask before building.

To check on the real devices (owner):

- [ ] iPad: layout, swipe, flyouts, above all dragging in arrange.
- [ ] APC: fader pickup, LED colours, holding a preset pad to store.
- [ ] Multiview: the small faders under the preview (never rendered by the agent).
- [ ] DeckLink: frame rate change, Ctrl+C; late / dropped counts (printed when it closes) now that the card holds 3 frames, not 5,
  above all fill + key; then with `--decklink-frames 2`.
- [ ] Songs of a timeline: on a real sound card (never tried: tests use a fake one), above all 3 channels, unplugging it, and the delay to the wall.
- [ ] The music player: on a real sound card (crossfade, fade out, whether matched songs sound equally loud), dragging in the playlist on the iPad.
- [ ] Linked music folders: with a real library and a USB disk that is unplugged and comes back (until then: choose the file again or rescan).
- [ ] Beat detection with real music at the input; measure the 59 songs again with the raised limits.

Timelines, still to build: recording fader moves; clips from the APC; pinned beats and parts of a song in the page; outputs on
several sound devices; a song's own volume; loops; preview on the outputs while building.

To confirm (placed without asking): TAP is the lowest button on the right of the APC; KEY 1 / 2 AUTO are on Shift + red
button 1 / 2.

To tidy up:

- [ ] README, TODO and HANDOFF partly describe the old pages and the old beat detection.
- [x] The old shows are in `shows/showcase` (2026-12-21), with the presets and the resolution set there; `tutorial/show` has only
  the lessons.

## Plan (Dec 2026): the owner's scenes in the player

Goal: the **inner subpatches** of the owner's patch https://cables.gl/p/yJBR4l run as standalone scenes in this
repo's player. Scene selection, overlays and transitions are done by the player (the switcher, mixer.rs), not by
the patch's own sidebar. The top-level dispatching (Sidebar, DropDown, RouteTrigger, RouteBoolean, ExternalCanvas,
ForceCanvasSize) is not needed. Sections 0–6 below stay the backlog; this plan comes first.

What the patch contains (fetched into `.corpus/url/yJBR4l/`, 8 v2 subpatch ops in `extraOps`, 173 inner ops,
57 inner op types already ported):

| Scene | Inner ops | Missing ops |
|---|---:|---|
| Base_Stripes | 21 | – |
| Base_SlowVideoBackground | 12 | – |
| Base_DifferentBackgrounds | 29 | Sidebar.DropDown_v2 |
| Base_Laser | 38 | Gl.RenderToTexture (old), Graphics.Meshes.Triangle |
| Base_RayMarching (Mandelbulb) | 12 | Graphics.OrbitControls |
| Overlay_PhpddLogo | 20 | Gl.Textures.TextureSVG_v2 ×4, TextureInfo_v2, Sidebar.XYPad, Sidebar.DropDown_v2 |
| Overlay_TextClock | 24 | Sidebar.XYPad, TextInput_v2, ColorPicker_v3, Number.TriggerOnChangeNumber, Date.DateDifference, Date.DateIsoToTimestamp, String.StringReplace, String.NumberFormatter |
| AudioAnalyzer | 17 | WebAudio.AudioBuffer_v2, AudioBufferPlayer_v2, AnalyzerTexture_v2, Sidebar.DropDown_v2 |

(All also use Ui.SubPatchInput / SubPatchOutput, which extraction removes.)

Each scene's interface (`attachments.ports_json`) is only: a trigger in (`exe` / `render`), `Visible` (value 1) and a
sidebar object in/out (into an inner Sidebar.Group). AudioAnalyzer sets the variable `audioSmoothedVolume`, which no
scene reads, so scenes are independent and can run as separate engines.

### P0. Measure before deciding (owner's machine; the agent shell only has software GL)

- [ ] Chrome, now, no code: per base scene (DropDown 0–4) at 1080p, frame ms from the patch's Performance op.
      Two viewer windows side by side on different scenes (stand-in for two engines): fps + Chrome GPU process memory
      (Activity Monitor). JS baseline and an upper bound for two engines.
- [ ] Player: count bytes of textures/renderbuffers it creates and deletes (cgl), print current + peak in `play`
      and `bench`. Exact VRAM use instead of the estimate (~230–310 MB per engine with every scene shown once).
- [ ] After P1: native frame time per scene file vs the Chrome baseline. Mandelbulb raymarching (15 iterations,
      full HD) is the expected hot spot.

### P1. Scenes as standalone patch files

- [ ] Extractor (TypeScript, run after `play:url` / a `scenes:extract` task): for each `extraOps` subpatch write
      `.corpus/url/<id>/scenes/<Name>/patch.json`. Map `opId` → objName (op JSONs in `.deps/cables`, plus the
      project's own patch ops), replace SubPatchInput by a MainLoop that drives what `exe`/`render` drove, set
      `Visible` to its `ports_json` value, leave the sidebar object unlinked, drop SubPatchOutput. Keep the op order
      of `subpatch_json` (animFrame order, Math.random draws). The player needs no subpatch logic.
- [ ] Overlays need a transparent clear so they can be layered (check the MainLoop settings the extractor writes).
- [ ] "mine" conformance suite: one case per scene file (cables renders the same file); references only when the
      owner runs them. TextClock shows the wall-clock date: freeze or exclude.
- [ ] Ports, in this order (first end-to-end result with no new ops):
  1. Stripes, SlowVideoBackground: run as they are.
  2. Inner Sidebar ops as value holders with stored values: DropDown_v2, XYPad, TextInput_v2, ColorPicker_v3
     (Sidebar.Group exists) → DifferentBackgrounds.
  3. Gl.RenderToTexture (old), Graphics.Meshes.Triangle → Laser. Graphics.OrbitControls → RayMarching.
  4. TextureSVG_v2 (`resvg` crate), TextureInfo_v2 → PhpddLogo. The SVGs are up to 4540×1250, larger than the
     1080p output; fine, but costs ~70 MB.
  5. TriggerOnChangeNumber, DateDifference, DateIsoToTimestamp, StringReplace, NumberFormatter → TextClock.
  6. Audio: AudioBuffer_v2 + AudioBufferPlayer_v2 decode the file (symphonia) and feed the analyzer, no sound out;
     AnalyzerTexture_v2; opt-in flag to use the live input (`--audio-in`) instead. Check what the AudioAnalyzer
     scene renders on its own. File playback with sound + A/V sync is a separate, later feature.

### P2. Scene host in the player

- [ ] `play` with a set of scene files: select the base scene, cross-fade between scenes (mixer), overlays as extra
      layers.
- [ ] Rehearsal: follow saves on cables.gl (`play:url`), re-extract, reload only the scenes that changed, cross-fade
      instead of cutting. Show: a pinned local snapshot, no network access; the default for show runs.
- [ ] Optional: preview/program (next scene at 1/4 res, full quality only during the fade). Gate: P0 numbers; two
      engines on the Mandelbulb scene must stay < 16.7 ms.

### Open (decide by measuring or when needed)

- Overlays: separate layers composited by the mixer (premultiplied) vs rendered in the same engine as the base.
  Decide by rendering base + overlay in cables and comparing with the native two-layer composite; assumed: layers.
- Scene parameters (inner XYPad, TextInput, ColorPicker, DropDown): stored values for now. Live control already exists:
  the SEL strip and the editor's live value edits (`play --control` and the browser bridge were removed 2026-12-19).

### Alongside

- [ ] Syphon with a real client (Resolume / OBS / Syphoner), see 3.
- [ ] Fill + key on two HDMI outputs (not built yet), see 3.

## 0. First steps on your machine

- [x] `cargo build --release` in `player/` with network access → `Cargo.lock` generated and committed.
- [x] `mise run deps` (clones cables, cables_dev, gl-matrix at pinned commits into `.deps/`), `mise run corpus:fetch`.
- [x] `mise r conformance --suite ops` → macOS (Apple GPU, ANGLE/Metal): 43 cases, 40 match, 3 close (TextTexture).
- [x] macOS ANGLE: pinned prebuilt (kivy/angle-builder) fetched by `mise run deps`, copied next to the binary by
      `laterna:build`. Linux: Mesa EGL works out of the box.
- [ ] `mise run bench` on the target machine with a GPU — the VM numbers in README are software GL only.
- [ ] Try your own patches: export from cables, then
      `laterna render --patch patch.json --out out/ --frames 1-120 --assets <export dir>`; the report.json
      lists unsupported ops → prioritise below.

## 1. Ops (real-world coverage)

Current versions in the cables checkout (`.deps/cables/src/ops/base/<Op>/`):

Math / logic / trigger (cheap, high frequency):
- [x] Ops.Math.MapRange, Round, Clamp, Divide, Subtract, Compare.GreaterThan / LessThan / Between
- [x] Ops.Anim.SineAnim, LFO_v4, Smooth, RandomAnim_v2, SimpleAnim_v2, BoolAnim, AnimNumber
- [x] Ops.Trigger.Repeat_v2, TriggerCounter, GateTrigger, TriggerOnce
- [x] Ops.Boolean.TriggerChangedTrue / TriggerChangedFalse, IfTrueThen_v2
- [ ] Ops.Color.ColorPalettes
- [ ] OrbitControls (Translate done) (latest version; headless = default view, no mouse)

Rendering:
- [x] Ops.Gl.RenderToTexture_v3 (framebuffer pass; cgl has FBO stacks already)
- [ ] More ImageCompose effects (done: FastBlur_v2, Blur, Hue, ClampTexture_v2, ColorMap_v2, Perlin/CellularNoise_v2): DrawImage_v3,
      Clarity … (most are 1 shader + a few uniforms)
- [x] Ops.Gl.Textures.CopyTexture_v3
- [ ] Ops.Gl.Phong.LambertMaterial_v2 + lights; Phong materials
- [ ] Shader modules / ShaderEffects (inject code into materials via {{MODULE_*}}; cgl.rs Shader already has the module slots)
- [x] Arrays: Array_v3, RandomNumbersArray_v4, Array3GetNumbers
- [ ] Array math
- [ ] Ops.Gl.Meshes.PointCloudFromArray_v2 + Ops.Gl.Shader.PointMaterial_v6
- [ ] Ops.Gl.MeshInstancer_v4 (instancing support exists now: `Mesh::set_instanced`, divisor attributes)
- [ ] glTF (Ops.Gl.GLTF.*) — consider the `gltf` crate
- [ ] Sidebar ops (Ops.Sidebar.*) → headless: just output their default values
- [ ] Input devices (mouse, keyboard, MIDI, OSC) → default outputs; later real input via OSC/MIDI crates
- [ ] Text: TextMesh_v3, older TextTexture versions; FontFile ops (load a .ttf/.woff from assets →
      register in `FontDb.extra_dirs` / load by path; woff2 needs a decoder crate)
- [ ] Old op versions used by the corpus (Ops.Gl.Matrix.Transform, Ops.Sequence, Ops.Gl.Meshes.Circle …) — only
      if your patches use them; current-version patches are the target.

## 2. Timeline / animation

Done: animated ports, easings, loops, patch timer, timeline ops (see README).
- [ ] Ops.TimeLine.TimeLineFrame_v2, TimeLineLength (needs animMaxTime over all anims), TimeLineRewind,
      TimeLineTogglePlay, TimelineConfig, Ops.TimeLine.Anim (anim objects + "clips": EASING_CLIP keys play another
      Anim by variable name — currently evaluated as absolute)
- [ ] Key callbacks (`cb` on keys) are not serialized, ignore unless needed
- [ ] Animated *string/bool* ports: values are numbers in cables too; check ops that read them as bool
- [x] Live control from the browser UI: `play --control` + bridge/native-bridge.js (port values, triggers, variables)
- [ ] Timer play/pause/time over the control socket; values back from the player (e.g. for UI feedback)

## 3. Outputs (need hardware, documented in README "Live outputs")

- [x] Window / fullscreen on a chosen display (`play`: winit + EGL/ANGLE surface, vsync). Later: own present thread, Wayland
- [ ] Fill + key on two HDMI outputs (same frame; alpha as grey on the second)
- [x] Syphon output (macOS): `play --syphon <name>`, IOSurface shared with ANGLE, vendored Syphon core.
- [ ] Syphon: verify on the machine (the agent sandbox blocks distributed notifications / Mach ports):
      `play --no-window --syphon t --seconds 10` + `syphon-grab --server t --out f.png`, then a real client
      (Syphoner, Resolume, OBS). `glFinish` before publish stalls the CPU each frame; use a sync object if it shows.
- [ ] Inputs (after outputs): Ops.Gl.Textures.WebcamTexture mapped to a Syphon client (`SyphonClient` exists; bind
      its IOSurface as a texture like the server side) or a DeckLink input, chosen by CLI flag.
- [x] DeckLink SDK 16.6 headers vendored in player/crates/laterna-io-decklink/vendor/decklink (`mise run decklink:sdk` guides the download,
      checks and extracts; only the include folders, EULA clause 0.1).
- [x] DeckLink output (`play --decklink`, `decklink-list`): C++ shim over DeckLinkAPIDispatch, scheduled playback of
      8-bit BGRA, PBO readback, fill / key-as-grey / external + internal keyer. Output checked by the owner on real
      hardware (Dec 2026).
- [x] DeckLink: frames packed on the GPU (8-bit YUV 4:2:2 without a keyer, BGRA for the keyers, key as grey) and
      scheduled from a sender thread per ME (Dec 2026). Not yet checked on hardware.
- [ ] DeckLink: 10-bit YUV (v210) output (the same GPU pass, other packing) if 8 bit shows banding; audio is not
      handled.
- [ ] DeckLink with a window (`play --decklink` without --no-window): the window loop uses the system clock while the
      card blocks presents; fine for previews, use --no-window for playout.
- [ ] Compositor alpha: currently forced to 1; make it per-output
- [ ] ProRes 4444 + alpha offline render exists (`tools/render-prores.ts`)

## 3b. Switcher (live/, web page)

- [x] Model: one scene pool in groups, background / key per patch, restart on take per patch / group, any number of key
      layers per ME, sources shared between MEs (render once), one show clock (Dec 2026). The Operate page shows it.
- [x] Failure containment (docs/agent-notes/review-2026-12-16.md S1, S2, S5, S8, S10, P2): see docs/agent-notes/handoff-2026-12.md "What fails takes only itself down".
      Not checked on hardware: pull a DeckLink cable / the reference while on air, unplug the LED display; does the second
      output of a synchronized pair go on when the first one is closed?
- [x] Failed outputs are opened again by themselves (reopen.rs), countdown on the control page. Not checked on hardware.
- [x] A dropped source frees its programs, meshes and mixer (S3); tick-based animation time (P1); the editor's file
      routes stay inside their folders (S9).
- [x] A patch that hangs or asks for huge arrays no longer takes the show down (S12, S14): see docs/agent-notes/handoff-2026-12.md "A patch that hangs".
      Left: the trigger limit starts with the first frame, not while a patch loads.
- [x] Fonts and audio inputs shared by the process (P7, S11), the web state built once for all pages (P8, P4), live images
      decoded in the background (P10), serialized GL gives way while loading (P3). Not checked: unplug an audio interface
      on air; late frames while a heavy patch loads, on the show machine (P3: if shader compiles show on ANGLE/Metal, a
      program binary cache).
- [ ] Check on a Mac with an HDMI display: the mode switch (and back), the warnings on the control page, and whether single
      missed refreshes ("window 33 ms") stay with the output fullscreen and opaque on its own display.
- [ ] Open from docs/agent-notes/review-2026-12-16.md: S6 (PIN length, lockout), then P9 (video decoder threads, measure).
- [x] Video (2026-12-19): planes to the GPU and a YUV→RGB shader instead of swscale to RGBA (same numbers as swscale,
      off by at most 1 in `shader_matches_swscale`); live, GPU decoding (VideoToolbox / VAAPI) and drawing from the
      decoder's memory (IOSurface on ANGLE, dma-buf on Linux); renders stay software. VP9 with alpha now decodes through libvpx
      (FFmpeg's own vp9 decoder dropped the alpha). Owner: `mise run video:probe
      <clip>` on the Mac (which path each way took, ms per frame, PNGs to compare), `mise r conformance --suite ops
      --only video-texture-v4-still`.
- [ ] Video, not tried on hardware yet: the zero-copy paths (IOSurface binding, rectangle targets on older ANGLE, VAAPI
      dma-buf on Intel/AMD), ProRes 4444 alpha through VideoToolbox as BGRA, how many clips at once. On NVIDIA/Linux:
      software.
- [ ] Video: move to rsmpeg once it builds against FFmpeg 9 (0.18 fails on 5 removed AVCodec fields); the FFI to swap
      is in `laterna-base-media/src/video/hw.rs`.
- [ ] Signal flow page: MEs, feeds and outputs with live tally and an inspector to edit (replaces /outputs).
- [ ] Show page: fps, clock, audio, MEs, groups (now only in show.json).
- [x] Setup: DeckLink wizard on the web page (live/decklink_wizard.rs).
- [x] The wizard on the page works with the real card (owner, 2026-12-19); the terminal `decklink-setup` is gone.
- [ ] Later: what `play` did and the switcher does not (`play` was removed 2026-12-19): play a single `patch.json` given
      as a file (today it has to sit in a show folder), and reload on save without the editor (`--watch`; today only
      shader folders are polled).
- [ ] Cross-feed: an ME's program as a source of another ME.
- [ ] Shared sources only between MEs of the same frame size; MEs of different sizes each render their own.
- [x] Frame timing per stage and cost per patch on the web page; per-patch frame rate caps with hold / crossfade.
- [ ] Per-op self time (`Engine::with_op`), top ops per patch on the page; shader compiles counted per op.
- [x] GPU time (EXT_disjoint_timer_query; works on ANGLE/Metal, M4 Max: 64-bit counter, about 0.3 ms floor per
      range): per source frame and per ME stage (mix, outputs, multiview), sampled one frame in 8 (gpu_timer.rs).
- [ ] Without timer queries (Linux drivers that lack them): the fence ("GPU done after") as a fallback.
- [ ] Present time per output, DeckLink late / dropped counts live (`cn_dl_output_stats` once a second); show the
      card's queue wait and the vsync swap as pacing, not as cost.
- [ ] `play` / `play --no-window`: the same stage timing on stderr.
- [ ] shows/showcase on the show machine: the DeckLink device numbers in show.json (shows/neoscon-live had 0 = background, 1 = fill + key
      as placeholders), the LED window's display, the bigscreen shaders' cost at 1080p50 (they are fbm-heavy:
      liquid marble 6 octaves × 3 warps) and how they look on the big screen.
- [x] Lower thirds: texts are the variables `name` / `role`, SEL text fields (live off air, on Enter on air).

## 3d. Hardware control: APC Mini MK2, OSC, BPM (concept agreed 2026-12-14)

The model is the old openrndr show's `midi/ApcMiniBind.kt`. Build in steps, each reviewed by the owner.

1. [x] **Brightness.** Each ME has a brightness (`Action::Brightness`, kept in layout.json, slider under FTB). Each
   output has a trim (`"trim"` in show.json, a slider on /outputs, in effect at once). Output = picture × ME brightness
   × output trim; only the colour is dimmed, alpha stays (keys keep their shape).
2. [x] **APC Mini MK2** (live/apc.rs, crate `midir`; one device, switched between the MEs). Built without the
   device: needs a test on the real APC (LED colours, port name, hotplug on macOS and Linux). The 8 × 8 pads, top to bottom, are
   fixed: rows never move up when an ME has no keys.
   - row 0: SEL (the patch whose controls the faders move);
   - rows 1 to 2: KEY 1 and 2, arm or disarm only (armed blinks), CUT or AUTO takes them;
   - row 3: PGM;
   - row 4: PVW;
   - rows 5 to 6: free;
   - row 7: SEL presets 1 to 8 (press: recall, hold or Shift + press: store).

   The columns are the patches, 8 per page. The round buttons are fixed:
   - right, from the top: CUT, AUTO, (free), page forward, page back, tap tempo, next ME, (free; Shift is the
     APC's own button); the first five as on the control page (owner, 2026-12-16; no FTB);
   - bottom: page back, page forward, KEY 1 AUTO, KEY 2 AUTO.

   Faders 1 to 8 move the SEL patch's first 8 controls. The rightmost fader is the current ME's brightness. All
   faders use pickup (soft takeover): a fader acts only once it reaches the current value. The control page shows,
   per fader, the value and the real fader position. LEDs all at full brightness: idle pads grey, PGM red, PVW green, SEL blue, picked key yellow, armed blinking. The
   row order is shared with the control page and is still open; make it one setting both read.
3. [ ] **OSC in, with feedback** (tally, values). Chataigne stays the show control; no rebuild of it.
4. [x] **Beat** (live/beat.rs, owner decisions 2026-12-16): tempo from the sound, TAP (page, APC), resync, ×2 / ÷2; values
   follow the beat or the sound; one attack and release for all.
   - [ ] MIDI clock; the beat as a variable patches can read; hits tried with real music.
   - [ ] Check the tablet layout of the control page on the real iPad (home screen app, swipe, flyouts).
5. [ ] Later: a cue list (PVW + preset + AUTO steps, one button to go on).

## 3c. Design review (Dec 2026, read-only; ranked)

Done (12 Dec): Syphon without clients does nothing (glFinish kept while a client is connected: owner decision);
feeds per key layer from Rust; one key-name rule; `output::present_all` / one frame loop for play; one
`Gl::program` (link status checked everywhere); actions carry the patch id; `live/show.rs` with tests per
show.json shape; unknown flags rejected; `Bus::frame` split along its timing stages; one compositor (`mix` mixes
with `weighted_sum` like live); typed ME config (`MeConfig`, checked when the show is read); `Fresh` for the
restart-on-take copies of PVW and the keys.
Open (left on purpose, 12 Dec): Packer's GL state save/restore stays while `play` runs outputs on the engine's own
context (cgl caches the bound program / VAO / framebuffer; a pack pass that changed them would break the next frame);
it can go once outputs only run on bus contexts, and needs a DeckLink run to check. Fewer allocations per effect:
needs a profile on the show machine first (no GPU here).

## 4. Integration with the cables editor

- [ ] Receive patch updates from the browser editor (watch an exported patch.json, or a WebSocket bridge that sends
      the patch JSON + port changes); hot-reload into a new engine and cross-fade with the mixer
- [x] Variables (patch.setVarValue / Ops.Vars.*) for external control (control socket, {"var": …})
- [x] Editor (live): parameter edits go live through cables_ui's portValueEdited event (host.html, no CABLES.Port patch)
- [ ] Bridge: test against cables.gl's CSP

## 5. Engine / fidelity

- [ ] Ports set from animated values fire `changed` after the frame; JS fires it inside `get()` when an op reads the
      port during render. Fine for all current cases; revisit if an op caches in onChange *and* reads during render.
- [ ] Subpatches (patch ops / blueprints): flatten on load
- [x] `cgl.maxTexSize` is GL_MAX_TEXTURE_SIZE of the context (`Cgl::max_tex_size`, `check_texture_size`)
- [x] Texture GL objects are deleted on drop; `texture::LIVE` counts them (test: 60 TextTexture refreshes, no growth)
- [ ] Glyph hinting: TextTexture is "close" not "match" because Chrome uses FreeType slight hinting. Options:
      accept, or use a FreeType binding crate on Linux only.
- [ ] Corpus: see report for per-patch op lists. Remaining "differ" with every op supported:
  - embedding-basic: old bundled runtimes give every Port (and every CGL.Texture) a v4 uuid (`this.id=O()`,
    31 Math.random draws each); the current runtime doesn't. Seed-0 `Math.seededRandom` ops therefore start at a
    different stream position. Matching needs an "old runtime" mode (count ports/textures created before the op).
  - drumcode-scene3: frames 30+ match at SSIM ~0.97, frame 1 shows the scene before assets/env are applied
    (native) while the reference is fully loaded — check what the reference waits for on frame 1.
  - oscillating-wave: visually the same; SSIM ~0.8 from thin line rasterization (LinesArray).
- [x] Round 5b: ImageCompose_v2/v3 (both namespaces), Rectangle_v2, Sphere_v2, Cube_v2 (old name), MathExpression
      (own evaluator for the `with(Math)` expression subset), DepthTest (both names), AspectRatio, old-name
      BrightnessContrast / Twirl_v4 / Noise_v2, WebP textures (image-webp; exports ship WebP named .jpg).
- [ ] Old switch ports: old runtimes give every inSwitch/inValueSelect a linkable "<name> index" port; kaleido links
      EdgeDetection_v4."Blend Mode index", cem-tracer Mouse_v3."Area index". Needs the switch options per port
      (Builder::in_switch with the value list) so a linked index can select the value.
- [ ] phobia-poster (every op supported now): the reference stays black (clear colour only) while native shows the
      star cluster and the sphere. Suspect the old OrbitControls camera (initial radius 0.05, inside the sphere) —
      check in Chrome with CONF_DEBUG_EVAL (e.g. the view matrix) before changing anything.
- [ ] Next corpus ops: Html/WebAudio/MQTT/Sidebar ops (headless defaults), Array ops used by ayb-* and cem-tracer.
- [ ] CGL.RANDOM_TEX is wired for ImageCompose effects only (gl/image_compose/effect.rs); materials using it would need the
      same unit-7 bind.

## 5b. Crate APIs: rough spots (found while writing the READMEs, 2026-12-19)

- [ ] laterna-algo-frametime holds three unrelated things (`Steady`, `SwapDelay`, the statistics); `SwapDelay.s`.
- [ ] laterna-algo-keyframes: loop modes and easings as `u32` constants (enums?); `Timer::default()` starts paused.
- [ ] laterna-algo-audio-spectrum: `analyse` panics unless it gets exactly `fft_size` samples; settings are public next to
      private fields, so a struct literal with `..Default` does not compile.
- [ ] laterna-base-gl: row order differs (`read_rgba` / `Packer::push` top first, `pack::Readback` bottom first);
      `proc_address` vs `egl_proc`; `destroy()` must run inside a GL turn (easy to get wrong).
- [ ] laterna-base-media: `delivered` counts samples in `AudioIn`, callbacks in `Sink`; `AudioNode` (a Web Audio idea) lives here;
      size types `u32` vs `usize`; `pixelfont::text` takes 8 positional arguments.
- [ ] laterna-source: `frame` gets no size; `number()` has one use (`outSeconds`); `note()` and `take_log()` overlap.
- [ ] laterna-source-cables: `Patch::load` always uses the crate's own registry (`ops::Registry` public but useless
      outside); `Patch.engine` is public and laterna-render reaches into `cgl`; `path: &str` where ISF takes `&Path`.
- [ ] laterna-source-isf: `from_source(ctx, src, vs, dir)` (two strings in a row); a live `Env` opens the "Default" audio input
      when an audio input is declared. Shadertoy: `iChannelTime` = TIME, `iMouse` = 0, alpha forced to 1.
- [ ] laterna-io-decklink: `size_cpu` / `fps_cpu` / `send_cpu` unused; `present` needs the context at the mode's
      size; specs are strings (`"0:1080p50:fill"`) and errors say `--decklink` also on the web page; the wizard's
      JSON protocol is untyped.
- [ ] laterna-io-syphon: no `SyphonServer::name()`; `pump(seconds)` discovers and waits; dropping a server without
      `close` leaks GL objects.
- [ ] laterna-render: `--patch` also takes .fs / image.glsl; help says "10 s + k/60 s" but shaders run at k/60 s;
      flags ignored for shaders without a warning; `bench` only takes patches; shares `source_kinds.rs` by `#[path]`.

## 5c. Restructuring: left over (2026-12-19, see docs/agent-notes/restructure-done-2026-12-19.md)

- [x] `Switcher::start(config, show, ports)` in laterna-core: the command loop, routing, DeckLink setup, measuring,
      watchdog and multiview drawing out of the binary (which keeps `shell/`: winit, keys, windows, presenting).
- [x] show.json through laterna-core's `ConfigStore` port (laterna-store-folder's `ShowJson`).
- [x] `parking_lot` everywhere; one logger (`log` crate; the binary sets up `fern`, which also keeps the last lines).
- [x] `shows/*/state.json` in .gitignore (runtime state); the tracked shows force-add theirs (their starting state).
- [x] A scene's role (background | key) is stored in state.json `"roles"`; no name rule. Old formats are not read
      (layout.json, per-ME `folder` / `decklink` / `syphon`, `buses`, `laterna live`, `--edit`).
- [x] MEs, frame rate, DeckLink and display changes wait for one Apply in Setup: one request, one restart; one ME's settings alone restart only
      that ME (2026-12-21).
- [ ] Show-machine check: Apply of an ME's new size with its sections (only that ME goes black), of a renamed and a new ME (one restart).
- [ ] Control page: a way to set a scene's role (message `{"role": {id, role}}` exists), and read `"role"` instead
      of `"keyByName"` (then drop `keyByName` in page.rs).
- [ ] Show-machine check of the moved switcher: output windows (O, F, Outputs page), display rate, multiview, Q, a
      measuring run with `--out`, new MEs from the Outputs page (restart), an ME changed in place (its output window
      and DeckLink outputs come back, the multiview row resizes), DeckLink setup wizard.
- [x] laterna-core split in two (2026-12-19): laterna-core (the show as data, `api`, `ports`, `testing`) and
      laterna-switcher (the engine); every file of both under 300 lines.
- [ ] laterna-core still depends on laterna-base-gl for the ports' signatures (`Output::present`, `SourceLoader::load`
      take an `OffscreenGlContext`) and spawns threads in `ports::retire_on_thread` (a failed DeckLink card closed
      aside); both would need another port shape.
- [x] Answers through the snapshot instead of reply channels (owner, 2026-12-19): commands with an answer carry a
      `RequestId`, `Snapshot::answers` keeps the latest per kind; the DeckLink setup's question is in the snapshot
      (`SetupView`, typed in laterna-core's `api::wizard`). The ME-internal `me::Cmd::Route` acknowledgement stays a
      channel (between switcher threads only: applying a routing waits for each ME to open its outputs).
- [ ] The `Wizard` port still speaks JSON (laterna-io-decklink's `wizard::page` builds `json!` questions; the
      switcher's setup parses them into `WizardQuestion`, a test in io-decklink checks they parse): once io-decklink's
      restructuring is in, build `WizardQuestion` / take `WizardAnswer` there and make the port typed.
- [ ] Naming doubts, not decided: `Owner` (switcher side of `Handle`), `ValueCommand::Live`, window things as
      `OutputCommand`s, JSON key `"entries"` (code says scenes), `Cmd` next to `MeCommand`, `OutputError::GiveUp`,
      `ClockThread` / `Workers`, the binary's `shell/` folder, `ConfigStore` / `ShowJson`, `Windows` (port) next to
      `WindowCommand`, `OutputCommand::WindowShown` / `Displays`, `Routing`, `Ending`, laterna-switcher's `show::Show` next to laterna-core's `show`
      module, identifiers that point upward (`SWITCHER_VARS`, `wizard::page`, `Stage::Multiview`), user-visible texts that
      say "switcher". Small cables JS helper names: later.

## 6. Housekeeping

- [ ] Remove the `CONF_DEBUG_EVAL` hook from `conformance/lib/reference.ts` when no longer needed (or keep, it's opt-in)
- [ ] CI: GitHub Actions on Linux with Mesa llvmpipe + Chrome, run `mise r conformance --suite ops`
