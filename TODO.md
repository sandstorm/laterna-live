# TODO

Ordered by value for running real-world patches. Each op port = Rust op in `player/src/ops/`,
registration in `ops/mod.rs`, a case in `conformance/cases/index.ts`, then `mise r conformance --suite ops`.

## 0. First steps on your machine

- [ ] `cargo build --release` in `player/` with network access → generates `Cargo.lock` (not shipped, see HANDOFF.md).
- [ ] `mise run deps` (clones cables, cables_dev, gl-matrix at pinned commits into `.deps/`), `mise run corpus:fetch`.
- [ ] `mise r conformance --suite ops` → expect 43 cases: 39 match, 4 close. On a real GPU the numbers can shift slightly
      (references are rendered by Chrome on the same machine, so they should still match).
- [ ] macOS: set `CABLES_EGL` / `CABLES_GLES` to ANGLE's `libEGL.dylib` / `libGLESv2.dylib` (e.g. from a Chrome
      or Electron app bundle, or build ANGLE). Linux: Mesa EGL works out of the box.
- [ ] `mise run bench` on the target machine with a GPU — the VM numbers in README are software GL only.
- [ ] Try your own patches: export from cables, then
      `cables-native render --patch patch.json --out out/ --frames 1-120 --assets <export dir>`; the report.json
      lists unsupported ops → prioritise below.

## 1. Ops (real-world coverage)

Current versions in the cables checkout (`.deps/cables/src/ops/base/<Op>/`):

Math / logic / trigger (cheap, high frequency):
- [ ] Ops.Math.MapRange, Round, Clamp, Divide, Subtract, Compare.GreaterThan / LessThan / Between
- [ ] Ops.Anim.SineAnim, LFO_v4, Smooth, RandomAnim_v2, SimpleAnim_v2, BoolAnim, AnimNumber
- [ ] Ops.Trigger.Repeat_v2, TriggerCounter, GateTrigger, TriggerOnce
- [ ] Ops.Boolean.TriggerChangedTrue / TriggerChangedFalse, IfTrueThen_v2
- [ ] Ops.Color.ColorPalettes
- [ ] Ops.Gl.Matrix.Translate, OrbitControls (latest version; headless = default view, no mouse)

Rendering:
- [ ] Ops.Gl.RenderToTexture_v3 (framebuffer pass; cgl has FBO stacks already)
- [ ] ImageCompose effects via the generic `Effect` Spec in `ops/imagecompose.rs`: FastBlur_v2, Blur, DrawImage_v3,
      Hue, ClampTexture_v2, Clarity, ColorMap_v2, PerlinNoise_v2, CellularNoise_v2 … (most are 1 shader + a few uniforms)
- [ ] Ops.Gl.Textures.CopyTexture_v3
- [ ] Ops.Gl.Phong.LambertMaterial_v2 + lights; Phong materials
- [ ] Shader modules / ShaderEffects (inject code into materials via {{MODULE_*}}; cgl.rs Shader already has the module slots)
- [ ] Arrays: Array_v3, RandomNumbersArray_v4 (cables seeded random!), Array3GetNumbers, array math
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

- [ ] Window / fullscreen on a chosen display (winit + EGL/ANGLE surface, vsync, present thread)
- [ ] Fill + key on two HDMI outputs (same frame; alpha as grey on the second)
- [ ] Syphon (macOS) — zero-copy needs Metal (ANGLE-Metal IOSurface or wgpu)
- [ ] Blackmagic DeckLink: 1 channel fill-only, or 2 channels fill + key; async PBO readback, scheduled playback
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
- [ ] Corpus: 8 public exports all "differ" — mostly unsupported/old ops; see report for per-patch op lists.

## 6. Housekeeping

- [ ] Remove the `CONF_DEBUG_EVAL` hook from `conformance/lib/reference.ts` when no longer needed (or keep, it's opt-in)
- [ ] CI: GitHub Actions on Linux with Mesa llvmpipe + Chrome, run `mise r conformance --suite ops`
