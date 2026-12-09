# Conformance protocol

Both runtimes render the same patch under the same rules, so frames can be compared pixel by pixel.
`conformance/lib/protocol.ts` implements the reference side; keep it and this file in sync.

## Frame protocol

| | |
|---|---|
| Canvas | 640 × 360, device pixel ratio 1, no antialiasing |
| Clock | Virtual. It starts at 10 s (some ops treat a zero clock as "not started"). Frame *k* runs at 10 s + *k*/60 s. |
| Loading | The clock stands at 10 s while assets load, and no frames run. If loading stalls, the reference runs frames at that time and records how many in `loadFrames`. |
| Captured frames | 1, 30, 60, 120 |
| `performance.now()` | In the reference, it increases by 0.1 µs per call within a frame and resets each frame. Some ops divide by measured durations, and a frozen clock turns those into Infinity/NaN. |
| `Math.random()` | LCG, `seed = seed * 1664525 + 1013904223 (mod 2³²)`, returns `seed / 2³²`, seed 1234567. A native player must draw numbers in the same order as the JavaScript runtime. This includes draws the runtime makes for its own ids: `deSerialize` creates a uuid that uses 31 draws before any op is created. |
| Output | RGBA PNG, top row first. Only RGB is compared. |

## Comparison

Each frame is scored with a mean SSIM over 8×8 luma blocks, plus the share of pixels whose largest channel difference is more than 24/255.

- **match:** SSIM ≥ 0.98 and at most 0.5 % of pixels off
- **close:** SSIM ≥ 0.90 and at most 5 % of pixels off
- **differ:** anything else. **missing:** the native player produced no frame.

A case gets the verdict of its worst frame. The tolerances absorb rasterizer differences between GPUs and drivers. On the same driver (Mesa llvmpipe in CI), supported cases match exactly.

## Player CLI contract

Any player, in any language, can be measured as long as it implements:

```
<player> list-ops
    prints a JSON array of supported op names (objName, version included)

<player> render --patch <patch.json> --out <dir> --width <w> --height <h> --frames <k,k,...> [--assets <dir>]
    writes <dir>/frame_NNNN.png for each requested frame, plus <dir>/report.json:
    {"unsupportedOps": [...], "errors": [...], "renderer": "..."}
    exits 0 even when ops are unsupported (they simply do nothing)

<player> bench --patch <patch.json> --out <file.json> --width <w> --height <h> --frames <n> [--warmup <n>] [--no-draw]
    renders frames back to back and writes
    {"runtime", "renderer", "loadMs", "ops", "unsupportedOps", "cpuMs": [...], "totalMs": [...]}
    cpuMs = patch graph + GL calls issued; totalMs = cpuMs + glFinish
    --no-draw skips draw calls, so cpuMs measures the patch graph alone
```

## Patch format

The input is cables' own patch JSON (`{"ops": [{objName, id, portsIn, portsOut}]}`), the same format
cables saves and exports. Links may be stored on either side (`portsIn[].links` or `portsOut[].links`).
