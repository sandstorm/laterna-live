# laterna-render

Laterna Live's development binary. It renders frames of a cables patch, an ISF shader or Shadertoy code to PNG on
the frame protocol's clock (`docs/protocol.md`), measures frame times, and lists the ported ops. Callers: the
conformance harness (`conformance/native.ts`), the switcher's thumbnails, tutorial stills, ProRes renders, the
corpus op table. It links only laterna-content, the content crates and laterna-base-gl / -media: not laterna-core,
the switcher or the outputs.

## What it hides

- The clock: frame k of a patch runs at 10 s + k/60 s (the reference page starts its clock at 10 s); a shader's
  frame k at k/60 s. `--load-frames` repeats t=0 as the reference did while loading.
- Picking the content from the file (`patch.json`, `.fs`, `image.glsl`; `player/src/content_kinds.rs`, shared with the switcher).
- A headless GLES3 context, readback to PNG, the fixed `Math.random` seed (`--seed` changes it).

## Interface (CLI)

```sh
laterna-render list-ops                     # JSON array of the ported op names
laterna-render render --patch <file> --out <dir> [--width 640 --height 360] [--frames 1,30,60,120 | 1-180]
                      [--assets <dir>] [--load-frames n] [--seed n] [--params '{"name": value}'] [--no-draw] [--pace ms]
laterna-render bench  --patch <file> --out <file.json> [--frames 600 --warmup 60] [--no-draw]
```

- `render` writes `<out>/frame_NNNN.png` for the listed frames and `<out>/report.json`:
  `{"unsupportedOps": [...], "errors": [...], "renderer": "..."}`.
- `bench` (patches only) writes load time, op count and per-frame CPU and total (after `glFinish`) times in ms.
- `--params` sets a shader's controls before the first frame; `--pace` sleeps after each frame (at least that many
  ms and five times the frame's time) so a running show keeps the GPU.

Build: `mise run laterna:build` (or `cargo build --release` in `player/`). Feature `video` (default) needs the
system's FFmpeg.
