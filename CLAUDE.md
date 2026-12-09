# CLAUDE.md — working on cables-native

Native (Rust, no JS engine) player for cables.gl patches + a conformance suite that compares it frame by frame
against the real cables runtime in headless Chrome. Read README.md (what exists), TODO.md (what's next),
HANDOFF.md (decisions, history, gotchas), PROTOCOL.md (frame protocol + player CLI contract).

## Owner preferences (keep these)

- Maximum runtime performance: native ops in Rust, **no JavaScript engine** in the player, no Electron/web shell.
  The cables editor UI stays in the browser.
- **No Python.** Scripts/tooling are TypeScript run directly by Node 22 (type stripping, no npm packages), started via
  **mise tasks** (`mise.toml`).
- Use Rust crates where they fit (don't hand-roll decoders/rasterizers). GL is loaded via dlopen (EGL + GLES3).
- Every new op gets a conformance case that runs in both runtimes (old JS and new native).
- Targets: macOS + Linux, fullscreen/HDMI output, Syphon, Blackmagic DeckLink (1ch fill, or 2ch fill+key),
  fill+key on two HDMI outputs, ProRes 4444 with alpha for BMD players. Mixer cross-dissolves between patches.

## Commands

```sh
mise run deps                 # .deps/: cables, cables_dev, gl-matrix at pinned commits
mise run player:build         # cargo build --release in player/
mise r conformance --suite ops   # op cases only: reference (Chrome) + native + report  (the fast loop)
mise run conformance          # op cases + corpus; steps: conformance:reference|native|report, --only <id>
mise run bench                # JS vs native frame times (needs a GPU machine to mean anything)
node conformance/reference.ts --suite ops --only <case-id>   # one case, reference side
node conformance/native.ts    --suite ops --only <case-id>   # one case, native side
node conformance/report.ts    # → out/report/index.html + results.json
node tools/vendor-shaders.ts  # copy op shader attachments from .deps/cables into player/shaders (add op names in the list)
cd player && cargo test --release
CONF_DEBUG_EVAL='<js expr>' node conformance/reference.ts --only <id>   # print a JS value from the reference page after the last frame
```

Results: `out/report/results.json` (`cases[].verdict`, per-frame `ssim`, `badPixels`), images under `out/report/img/ops/<id>/`.

## Porting an op (the loop)

1. Read the JS source: `.deps/cables/src/ops/base/<ObjName>/<ObjName>.js` (+ `att_*` shader attachments).
2. Port 1:1 into `player/src/ops/<area>.rs`: create ports in the **same order and names** as the JS
   (`b.in_float("name", default)` …), defaults identical, `b.random()` where JS calls Math.random at construction.
   Logic in `changed` (onChange), `triggered` (onTriggered), `anim_frame` (onAnimFrame), `patch_loaded`.
3. Shaders: add the op to `tools/vendor-shaders.ts`, run it, `include_str!` from `player/shaders/ops/<Op>/`.
   `Shader::add_uniform` skips declarations already in the source; `toggle_define` for `#define`s.
4. Register in `player/src/ops/mod.rs`.
5. Add a case in `conformance/cases/index.ts` (PatchBuilder: `p.op`, `p.link`, `p.animate` for keyframes;
   optional `frames: [...]`). Run reference + native for that id, then report. Look at the images when SSIM < 1.
6. Update README status counts.

## Semantics that matter (learned the hard way)

- Port set fires `changed` only on change; arrays/textures always propagate. Links are created after values; creating
  a link pushes the out value. Hidden ports (`hidePort`) can't be linked.
- animFrame ops run in creation order and receive the **timeline time** (patch.timer), not wall clock.
- Random: LCG seeded 1234567; the runtime burns 31 draws (loading uuid) before creating ops.
- Shader programs are cached by source; uniforms are re-sent when a program changes owner (`uniform_owner`).
  After `Mesh::new` reset `e.cgl.state.vao = 0`.
- Textures from images/canvas are uploaded flipped (UNPACK_FLIP_Y) unless the op sets flip; canvas uploads with
  unpackAlpha=true are premultiplied.
- Chrome canvas text: see fonts.rs (`top_baseline`, `ascent_descent`, pixel-snapped glyph origins).

## Repo state notes

- `player/Cargo.lock` is committed. `mise run deps` also pins Chrome for Testing (reference browser) and, on macOS,
  ANGLE (`.deps/angle`); `player:build` copies ANGLE next to the binary, where `gl.rs` looks first.
- `out/` holds generated references/reports (not needed; regenerate).
- The original shaders in `player/shaders/` are copied unchanged from cables (MIT).
