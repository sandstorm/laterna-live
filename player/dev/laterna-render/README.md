# laterna-render

**Frames of a patch or shader as PNG files, on a fixed clock; frame times; the list of ported ops.**

A development binary, next to `laterna`: no switcher, no window, no outputs. It links only the source crates and
laterna-base-gl / -media.

## The frame protocol, briefly

To compare two renderers frame by frame, both must draw the same frames at the same times. So there is no wall
clock: frame *k* of a cables patch runs at **10 s + k/60 s** (the reference page in Chrome starts its clock at 10 s,
some ops treat 0 as "not started"), `Math.random` is a seeded LCG, and the picture is 640 × 360 unless asked
otherwise. A shader's frame *k* runs at *k*/60 s. The seconds come from the frame number (`FrameTime` at 60/1 of
laterna-algo-frametime), the same `f64` as `k as f64 / 60.0`, and the sources load as a render
(`Env::render(seed)`: no devices, Date.now() from the frame time). The whole contract is in `docs/protocol.md`.

```
 frame:        1          30          60          120
 patch clock:  10.017 s   10.5 s      11.0 s      12.0 s
 written:      frame_0001.png  frame_0030.png  frame_0060.png  frame_0120.png   + report.json
```

Every frame from 1 up to the last one asked for is run (patches depend on what happened before); only the frames
listed are written. What the file is decides how it is read, as in the switcher: `patch.json` is a cables patch,
`*.fs` an ISF shader, `image.glsl` Shadertoy code.

## Core Idea

```
 list-ops                  ──► laterna_source_cables::ops::registry() ──► stdout: ["Ops.Anim.AnimNumber", …]

 render --patch <file>     ──► OffscreenGlContext::new(width, height)
                               patch.json: Patch::load, Engine::frame(10 + k/60)   ┐
                               .fs / image.glsl: Isf, Source::frame(k/60)          ┴► <out>/frame_NNNN.png, report.json

 bench  --patch patch.json ──► load, warm up, run N frames (glFinish after each) ──► <out>.json with times in ms
```

Callers: the conformance harness (`conformance/native.ts`, `list-ops` and `render`; `conformance/bench.ts`), the
switcher's thumbnails (`player/src/live/thumbnails.rs`: `render --seed 7 --pace …`), `tools/tutorial-stills.ts`,
`tools/render-prores.ts`, `tools/corpus-ops.ts`. They find it as `player/target/release/laterna-render` or through
the env `LATERNA_RENDER`.

## Input

```sh
laterna-render list-ops
laterna-render render --patch <patch.json | name.fs | image.glsl> --out <dir>
    [--width 640] [--height 360]        # the picture's size
    [--frames 1,30,60,120]              # "1,30,60", "1-180" (inclusive), or both
    [--params '{"speed": 1.5}']         # shaders: their controls before the first frame
    [--assets <dir>]                    # patches: where their files are (default: the patch's folder)
    [--load-frames 0]                   # patches: frames run at 10 s first (the reference's loadFrames)
    [--seed 1234567]                    # patches: Math.random's seed
    [--no-draw]                         # patches: run the ops, skip the draw calls
    [--pace 0]                          # after each frame, pause max(ms, 5 × the frame's time): leaves the GPU to a show
laterna-render bench --patch <patch.json> --out <file.json> [--width 640 --height 360] [--frames 600] [--warmup 60] [--assets <dir>] [--no-draw]
```

## Output

```sh
$ laterna-render list-ops
["Ops.Anim.AnimNumber","Ops.Anim.BoolAnim","Ops.Anim.LFO", …]          # every objName with a Rust port, sorted

$ ls out/
frame_0001.png  frame_0030.png  frame_0060.png  frame_0120.png  report.json   # RGBA PNG, top row first
$ cat out/report.json
{"unsupportedOps":["Ops.Foo.Bar"],"errors":["…"],"renderer":"…"}
# unsupportedOps: ops of the patch not ported (they do nothing); errors: the log, GL errors, load warnings

$ cat bench.json
{"runtime":"native","renderer":"…","loadMs":41.2,"ops":57,"unsupportedOps":[],"cpuMs":[0.31,…],"totalMs":[0.52,…]}
# cpuMs: Engine::frame alone; totalMs: until the GPU is done (glFinish), one number per measured frame
```

Exit code 1 and `error: …` on stderr when the file does not load or a folder cannot be written.

## Example: does my patch look right at 2 s and 5 s?

```sh
cd player && cargo build --release -p laterna-render          # or: mise run laterna:build
# frames 120 and 300 are 2 s and 5 s after the start; 1280 x 720; files of the patch next to it
target/release/laterna-render render \
    --patch ../tutorial/show/2-dynamics/05-fast-hits/patch.json \
    --out /tmp/fast-hits --width 1280 --height 720 --frames 120,300
open /tmp/fast-hits/frame_0120.png                           # and read report.json for unsupportedOps
# a shader with a control set:
target/release/laterna-render render --patch ../tutorial/show/16-shaders/isf-plasma/plasma.fs \
    --out /tmp/plasma --frames 60 --params '{"speed": 1.5, "bands": 3}'
```

Feature `video` (default) decodes video files with the system's FFmpeg (macOS: `brew install ffmpeg`; Linux:
`libav*-dev`).
