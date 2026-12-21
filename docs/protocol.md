# Conformance protocol

Both runtimes render the same patch under the same rules, so frames can be compared pixel by pixel.
`conformance/lib/protocol.ts` implements the reference side; keep it and this file in sync.

## Frame protocol

| | |
|---|---|
| Canvas | 640 × 360, device pixel ratio 1, no antialiasing |
| Clock | Virtual. It starts at 10 s (some ops treat a zero clock as "not started"). Frame *k* runs at 10 s + *k*/60 s. |
| Loading | The clock stands at 10 s while assets load, and no frames run. If loading stalls, the reference runs frames at that time and records how many in `loadFrames`. Loading also waits until every `<video>` element with a source can play through and is playing. The reference plays videos on the wall clock, so only clips that look the same at every time compare; the native player plays them on the patch clock. |
| Captured frames | 1, 30, 60, 120 |
| `performance.now()` | In the reference, it increases by 0.1 µs per call within a frame and resets each frame. Some ops divide by measured durations, and a frozen clock turns those into Infinity/NaN. |
| `Math.random()` | LCG, `seed = seed * 1664525 + 1013904223 (mod 2³²)`, returns `seed / 2³²`, seed 1234567. Only ops draw from it: the runtime's own ids (`helper.uuid`, made by meshes, textures, geometries, anims, loading tasks) use a separate generator on the reference page, and so do cables' random textures (`Texture.getDefaultTextureData("random…")`: a fresh LCG of the same kind seeded 2345678 for each texture), so a native player only has to draw where op code calls `Math.random`, in the same order. Outside conformance renders (the switcher) a player may seed from the clock, like a browser. |
| Timers | `setTimeout` / `setInterval` run on the virtual clock: due = clock + max(delay, 4 ms), where the clock is the running timer's due time inside a timer callback and the frame time otherwise. Due timers run at the start of a frame, in due order, before the frame's callbacks. Exception: while loading, timers of at most 100 ms run in real time (loading goes through them: cables' loading timeouts, Texture_v3's 30 ms reload), so they fire before the first frame. A chain of them (a short Interval) repeats in real time while the page loads; the native player fires it once before the first frame and continues it on the virtual clock, so such a patch is not comparable. Native: `Engine::timeout_due`. |
| Output | RGBA PNG, top row first. Only RGB is compared. |

## Comparison

Each frame is scored with a mean SSIM over 8×8 luma blocks, plus the share of pixels whose largest channel difference is more than 24/255.

- **match:** SSIM ≥ 0.98 and at most 0.5 % of pixels off
- **close:** SSIM ≥ 0.90 and at most 5 % of pixels off
- **differ:** anything else. **missing:** the native player produced no frame.

A case gets the verdict of its worst frame. The tolerances absorb rasterizer differences between GPUs and drivers. On the same driver (Mesa llvmpipe in CI), supported cases match exactly.

## Player CLI contract

Any player, in any language, can be measured as long as it implements the following. Laterna Live implements it in
`laterna-render` (player/dev/laterna-render), the binary next to `laterna`; the harness finds it as `paths.render`
(env `LATERNA_RENDER`, conformance/lib/config.ts).

```
<player> list-ops
    prints a JSON array of supported op names (objName, version included)

<player> render --patch <patch.json> --out <dir> --width <w> --height <h> --frames <k,k,...> [--assets <dir>] [--load-frames <n>]
    writes <dir>/frame_NNNN.png for each requested frame, plus <dir>/report.json:
    {"unsupportedOps": [...], "errors": [...], "renderer": "..."}
    exits 0 even when ops are unsupported (they simply do nothing)
    --load-frames n first runs n frames at t=0 (not written): the frames the reference rendered while its
    loading stalled (meta.json loadFrames)

<player> bench --patch <patch.json> --out <file.json> --width <w> --height <h> --frames <n> [--warmup <n>] [--no-draw]
    renders frames back to back and writes
    {"runtime", "renderer", "loadMs", "ops", "unsupportedOps", "cpuMs": [...], "totalMs": [...]}
    cpuMs = patch graph + GL calls issued; totalMs = cpuMs + glFinish
    --no-draw skips draw calls, so cpuMs measures the patch graph alone
```

Without `--sound` a render hears silence: its sound inputs stay closed. Laterna Live's `render` and `bench` also take
(not part of the contract; tools/audio-strength.ts uses them):

```
--sound <file>             the scene hears this sound file (wav, aiff, mp3, flac, m4a, ogg; mono mix, at 48 kHz) as its
                           sound input, the same on every run: before frame k the input has received the file up to
                           <start> + k/60 s; after the file's end, silence
--sound-start <s>          where in the file frame 0 is (default 0)
--audio-level <x>          how strongly the scene hears it, as its "audio" fader live (default 1; 0 silence)
--sound-follow <a>,<r>     spectrums follow the sound as live: up within a, down within r seconds (the show's
                           default 0.01,0.25); left out, as the analyser gives them
```

## Patch format

The input is cables' own patch JSON (`{"ops": [{objName, id, portsIn, portsOut}]}`), the same format
cables saves and exports. Links may be stored on either side (`portsIn[].links` or `portsOut[].links`).
