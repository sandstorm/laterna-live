# TODO

Ordered by value for running real-world patches. Each op port = Rust op in `player/src/ops/`,
registration in `ops/mod.rs`, a case in `conformance/cases/index.ts`, then `mise r conformance --suite ops`.

## 0. First steps on your machine

- [x] `cargo build --release` in `player/` with network access → `Cargo.lock` generated and committed.
- [x] `mise run deps` (clones cables, cables_dev, gl-matrix at pinned commits into `.deps/`), `mise run corpus:fetch`.
- [x] `mise r conformance --suite ops` → macOS (Apple GPU, ANGLE/Metal): 43 cases, 40 match, 3 close (TextTexture).
- [x] macOS ANGLE: pinned prebuilt (kivy/angle-builder) fetched by `mise run deps`, copied next to the binary by
      `player:build`. Linux: Mesa EGL works out of the box.
- [ ] `mise run bench` on the target machine with a GPU — the VM numbers in README are software GL only.
- [ ] Try your own patches: export from cables, then
      `cables-native render --patch patch.json --out out/ --frames 1-120 --assets <export dir>`; the report.json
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
- [ ] Live control from the browser UI: set timer play/pause/time over OSC/WebSocket (see 4.)

## 3. Outputs (need hardware, documented in README "Live outputs")

- [x] Window / fullscreen on a chosen display (`play`: winit + EGL/ANGLE surface, vsync). Later: own present thread, Wayland
- [ ] Fill + key on two HDMI outputs (same frame; alpha as grey on the second)
- [x] Syphon output (macOS): `play --syphon <name>`, IOSurface shared with ANGLE, vendored Syphon core.
- [ ] Syphon: verify on the machine (the agent sandbox blocks distributed notifications / Mach ports):
      `play --no-window --syphon t --seconds 10` + `syphon-grab --server t --out f.png`, then a real client
      (Syphoner, Resolume, OBS). `glFinish` before publish stalls the CPU each frame; use a sync object if it shows.
- [ ] Inputs (after outputs): Ops.Gl.Textures.WebcamTexture mapped to a Syphon client (`SyphonClient` exists; bind
      its IOSurface as a texture like the server side) or a DeckLink input, chosen by CLI flag.
- [x] DeckLink SDK 16.6 headers vendored in player/vendor/decklink (`mise run decklink:sdk` guides the download,
      checks and extracts; only the include folders, EULA clause 0.1).
- [x] DeckLink output (`play --decklink`, `decklink-list`): C++ shim over DeckLinkAPIDispatch, scheduled playback of
      8-bit BGRA, PBO readback, fill / key-as-grey / external + internal keyer. Not tested with hardware yet (the agent
      sandbox shows no devices): run `decklink-list`, then `play --no-window --decklink 0:1080p50` and check the
      "late / dropped" line printed on exit.
- [ ] DeckLink: 10-bit YUV (v210) output (GPU conversion pass) instead of BGRA, if the card's conversion costs
      quality or time; audio is not handled.
- [ ] DeckLink with a window (`play --decklink` without --no-window): the window loop uses the system clock while the
      card blocks presents; fine for previews, use --no-window for playout.
- [ ] Compositor alpha: currently forced to 1; make it per-output
- [ ] ProRes 4444 + alpha offline render exists (`tools/render-prores.ts`)

## 4. Integration with the cables editor

- [ ] Receive patch updates from the browser editor (watch an exported patch.json, or a WebSocket bridge that sends
      the patch JSON + port changes); hot-reload into a new engine and cross-fade with the mixer
- [ ] Variables (patch.setVarValue / Ops.Vars.*) for external control

## 5. Engine / fidelity

- [ ] Ports set from animated values fire `changed` after the frame; JS fires it inside `get()` when an op reads the
      port during render. Fine for all current cases; revisit if an op caches in onChange *and* reads during render.
- [ ] Subpatches (patch ops / blueprints): flatten on load
- [ ] `cgl.maxTexSize` is hardcoded to 16384 in TextTexture; query GL_MAX_TEXTURE_SIZE
- [ ] Texture GL objects: check Drop deletes textures (TextTexture recreates on every refresh)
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
- [ ] CGL.RANDOM_TEX is wired for ImageCompose effects only (imagecompose.rs); materials using it would need the
      same unit-7 bind.

## 6. Housekeeping

- [ ] Remove the `CONF_DEBUG_EVAL` hook from `conformance/lib/reference.ts` when no longer needed (or keep, it's opt-in)
- [ ] CI: GitHub Actions on Linux with Mesa llvmpipe + Chrome, run `mise r conformance --suite ops`
