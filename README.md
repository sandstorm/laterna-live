# cables-native

A native player for [cables.gl](https://cables.gl) patches, with no browser and no JavaScript engine.
It also includes a conformance suite that measures, frame by frame, whether the native player renders the same as cables.

- `player/`: the native player in Rust. OpenGL ES 3 is loaded at runtime through EGL, so Linux uses Mesa and macOS can use ANGLE on Metal. Crates are used where they fit (see [Dependencies](#dependencies)).
- `conformance/`: the test harness in TypeScript, run directly by Node 22 with no npm packages. It drives headless Chrome over the DevTools protocol.
- `corpus/`: the public cables exports used as real-world tests, pinned to commits.

The editor UI stays in the browser. The player loads the same patch JSON that cables saves and exports.

## Quick start

```sh
mise run deps            # cables, cables_dev, gl-matrix at pinned commits -> .deps/
mise run corpus:fetch    # public example patches -> .corpus/
mise run conformance     # reference frames, native frames, report -> out/report/index.html
                         # steps: conformance:reference / :native / :report; all take --suite ops|corpus, --only <id>
mise run bench           # frame times, JS vs native -> out/bench/results.html
mise run conformance:mixer   # cross-dissolve check + out/mixer/demo.mp4
```

Requirements: Node 22 and Rust (stable), both via mise. `mise run deps` pins the rest: Chrome for Testing for the
reference side (`CHROME` overrides it), and on macOS a prebuilt ANGLE (Metal) for the player's EGL/GLES 3, which
`player:build` copies next to the binary. Linux uses Mesa's EGL. `CABLES_EGL` / `CABLES_GLES` override the library paths.

## How conformance works

Two suites, both run on the original runtime ("old") and the native player ("new"):

1. **Op cases** (`conformance/cases/index.ts`, also saved as plain patch files in `conformance/cases/patches/`).
   These are small patches that each test one feature or one semantic detail. The reference is the *current* cables runtime, loaded straight from the git checkout. It runs as native ES modules, and a small server stands in for webpack's raw-loader, so neither npm nor webpack is needed.
2. **Corpus** (`corpus/exports.json`): real exports from public GitHub repos. Each one is rendered by the cables runtime it was exported with (2018 to 2025), so old patches are judged against the version they were made for.

Both runtimes follow the same frame protocol: a virtual clock, seeded `Math.random` and fixed frames (see [PROTOCOL.md](PROTOCOL.md)). The report scores each frame with SSIM and the share of pixels that differ.
Any player that implements the CLI contract in PROTOCOL.md can be measured, so a C++ or Zig player could be compared against the same references.

To add an op: port it to `player/src/ops/`, register it in `ops/mod.rs`, add a case to `conformance/cases/index.ts`, then run `mise r conformance --suite ops`.

## Status (10 December 2026)

**Latest run (macOS, ANGLE on Metal):** 261 op cases: 231 match, 23 close, 6 differ, 1 missing; 364 op types registered.
Corpus: 25 patches, 13 with every op supported, 253 of 532 op types in use ported; 7 match, 4 close (phobia-poster
was a blank-vs-blank match; see TODO).
Round 5 added Ops.Math.Math, Mouse_v3, BasicMaterial_v2, RandomCluster, ImageCompose Gradient_v2 and Noise.Noise_v2
(with the `CGL.RANDOM_TEX` shader lib), and Ops.Gl.Meshes.Rectangle_v4 (old name); then ImageCompose_v2/v3, Rectangle_v2, Sphere_v2, MathExpression,
DepthTest, AspectRatio and WebP textures; the 12 `r5-*` cases still need references.
The sections below are the history of earlier rounds.

**Op cases: 82. On macOS (Apple GPU, ANGLE on Metal): 78 match, 4 close** (the three TextTexture cases, glyph hinting;
RandomAnim_v2, a few Math.random values differ, motion matches). The first 43 cases on Mesa llvmpipe: 39 match, 4 close.
86 op types are ported:

- **Core:** MainLoop (v1 and v2), ClearColor, Transform, Scale, BasicMaterial_v3.
- **Meshes:** Rectangle_v4, Circle_v4, Cube_v2, FullscreenRectangle_v2.
- **Values and logic:** Timer_v2, Sum, Multiply, Sine, Modulo, Abs, Equals, Not, Integer, Number, Sequence;
  MapRange, Round, Clamp, Divide, Subtract, GreaterThan, LessThan, Between.
- **Animation:** SineAnim, LFO_v4, Smooth, RandomAnim_v2, SimpleAnim_v2, BoolAnim, AnimNumber.
- **Triggers:** Repeat_v2, TriggerCounter, GateTrigger, TriggerOnce, TriggerChangedTrue/False, IfTrueThen_v2.
- **Arrays:** Array_v3, RandomNumbersArray_v4 (cables seeded random), Array3GetNumbers.
- **GL:** Matrix.Translate, RenderToTexture_v3 (with depth buffer), Textures.CopyTexture_v3.
- **Textures:** Texture_v2 and Texture_v3 (PNG and JPEG via the zune crates, WebP via image-webp; format sniffed from the content).
- **Text:** TextMesh_v2 (shared glyph atlas per font) and TextTexture_v6 (auto/manual size, word wrap, weights, letter spacing, padding). Fonts are found by family name in the system font folders, with Chrome-like fallbacks (Arial → Liberation Sans/Arimo …), and rasterized with ab_glyph.
- **Timeline:** keyframe-animated ports (all 27 cables easings, cubic splines, loop off/repeat/mirror/offset) driven by the patch timer, plus TimeLineTime, TimeLinePlayer, TimeLinePlay, TimeLineSetTime, TimeLineLoop, TimeLineOverwrite, TimelineValue, AutoPlay.
- **Image composition:** ImageCompose_v4 and 23 effects: Color, Invert, Levels, BrightnessContrast, RgbMultiply, Pixelate, Posterize, BarrelDistortion, Vignette, Twirl, Kaleidoscope, WaveformGradient, FBMNoise, EdgeDetection, Wobble, ZoomBlur, FastBlur_v2, Blur, Hue, ClampTexture_v2, ColorMap_v2, PerlinNoise_v2, CellularNoise_v2.
- **Window:** `cables-native play` (`mise r play -- --patch p.json`): real time, window or fullscreen on a chosen display, vsync; renders at a fixed size and scales into the window.

Close cases: EdgeDetection on noise (SSIM 0.983; edge detection amplifies tiny float differences between GL drivers) and the three TextTexture cases (SSIM 0.96–0.99). Text layout and metrics match Chrome exactly; Chrome rasterizes canvas text with FreeType's slight hinting, ab_glyph doesn't hint, so glyph edges differ by a fraction of a pixel. TextMesh renders its atlas at ~360 px and minifies it, so those cases match.

**Corpus: 8 public patches, 135 op types in use, 29 of them ported.**
None of these patches has every op ported yet. The biggest missing pieces are:
- **Shader modules:** ShaderEffects inject code into materials.
- **glTF**
- **Point clouds and point materials**
- **Old op versions**
- **Input devices:** these become plain value outputs when no input is connected.

Exports from old cables versions (2018–2022) can't match pixel-exactly if they depend on `Math.random`. Those runtimes spend a 31-draw uuid on every port and link they create, which shifts the random sequence. Copying that per version isn't worth it, so patches built with current cables are the real target.

What the cases caught while porting:
- **Frame order:** ops update per frame in creation order (`anim-order-timer-first`).
- **Random numbers:** the current runtime spends 31 random draws on a loading-task uuid before creating any op (`material-random-default`).
- **Shader programs:** identical shaders must share one GL program, and uniforms must be re-sent when another shader takes over the program.
- **Image orientation:** cables uploads images flipped unless "Flip" is on (`texture-*`).
- **Pre-multiplied alpha:** WebGL ignores the premultiply flag for ImageBitmaps, so "Pre Multiplied Alpha" has no effect in Texture_v3 (`texture-alpha-flip-premultiplied`).
- **Hidden ports:** `Link.canLink` refuses ports with `hidePort` (TextMesh's texture output), so such links in a patch file are dropped.
- **Canvas text metrics:** with `textBaseline = "top"` Chrome puts the baseline at the OS/2 typo ascent normalized to 1 em, in 1/64 px; `fontBoundingBoxAscent/Descent` are the rounded hhea metrics relative to it; glyph origins snap to whole pixels.
- **Timeline clock:** onAnimFrame ops receive the *timeline* time (patch.timer), not the wall clock. Animated ports evaluate lazily on `get()` but fire their change event after the frame (EVENT_RENDER_FRAME), so ops that cache in onChange lag one frame, natively too.

Shader attachments and the CGL shader library snippets (blend modes etc.) come from the pinned cables checkout via `node tools/vendor-shaders.ts`.

## Benchmarks

`mise run bench` renders scalable stress patches (100 / 500 / 2,000 animated rectangles, each with its own small chain of math ops) on both runtimes, frames back to back. It reports median and 95th-percentile frame times.
`--no-draw` skips draw calls, which measures the patch graph alone.

Measured in a 2-core cloud VM **without a GPU** (Mesa llvmpipe, software rendering), median ms per frame:

| Patch | Ops | JS graph only | Native graph only | JS with draws | Native with draws |
|---|---:|---:|---:|---:|---:|
| stress-100 | 711 | 0.50 | 0.11 | 0.50 | 0.52 |
| stress-500 | 3,538 | 2.60 | 0.70 | 5.90 | 3.40 |
| stress-2000 | 14,137 | 38.3 | 4.75 | 33.4 | 21.7 |

Patch load time for stress-2000 is about 1,000 ms in JS and about 250 ms native.

Read the "with draws" columns with care. With software GL, the native player runs Mesa's rasterizer on its own thread, inside the measured time. Chrome hands that work to its separate GPU process, outside the measured time, and `gl.finish()` there doesn't wait for it. The graph-only columns are a fair CPU comparison. Real frame times need a run on the target machine with a GPU.

## Mixer (cross-dissolve)

```sh
cables-native mix --patch a.json --patch b.json --fade 2.0:1.5 --curve smooth --out frames/ --frames 1-300
```

Each patch runs as a layer with its own engine, clock and offscreen texture, all on one GL context. A compositor blends the layers onto the output.
The incoming patch is loaded ahead of time, and its clock starts when it becomes visible. `conformance/mixer.ts` checks that the result equals A before the fade, B after it, and A·(1−t) + B·t in between (max error 0.5/255).

## Offline render: ProRes 4444 with alpha

```sh
mise run render:prores -- --patch p.json --out clip.mov --key key.mov --seconds 10 --fps 50 --width 1920 --height 1080
```

This renders the patch with the native player and encodes ProRes 4444 with an alpha plane (ffmpeg `prores_ks`, profile 4444, 12-bit 4:4:4:4), for players such as Blackmagic HyperDeck.
`--key` also writes the alpha as a separate grey clip, for setups that play fill and key from two decks or outputs.
The patch needs a transparent MainLoop (`Transparent` on), or alpha is 1 everywhere.
Colour is premultiplied by default, as cables blends it; `--alpha straight` un-premultiplies it. Which one your keyer expects is a setting on the hardware side.

## Live outputs: not built yet

The player currently renders headless to PNG files. The output interface (`player/src/output.rs`) is meant for:

- **Window / HDMI:** a borderless fullscreen window on a chosen display, with vsync and its own present thread.
- **Syphon (macOS):** texture sharing. Zero-copy needs the Metal backend (ANGLE on Metal, or wgpu).
- **Two displays, fill + key:** the same frame on two HDMI outputs, colour on one and alpha as grey on the other, for external keyers.
- **Blackmagic DeckLink:** SDI/HDMI playout with asynchronous pixel readback and scheduled playback. Two modes: one channel, fill only; or two channels, fill + key from alpha.

Every alpha mode needs the patch rendered with a transparent MainLoop, and the compositor has to keep alpha. It currently forces alpha to 1, and that becomes a per-output option.

All three need hardware or SDKs that weren't available where this was built, so they have to be developed and tested on the target machine.

## Dependencies

Crates, all from crates.io: `serde_json` (patch files), `zune-png` / `zune-jpeg` / `zune-core` (image decode, PNG encode), `ab_glyph` + `ttf-parser` (fonts). GL/EGL are loaded with `dlopen` at runtime, no bindings crate.
`player/Cargo.lock` is committed.

## Layout

```
player/src/engine.rs     patch graph: ports, links, value/trigger semantics, frame loop
player/src/cgl.rs        CGL port: matrix stacks, shader assembly (as CGL.Shader), meshes, GL state cache
player/src/glm.rs        the gl-matrix functions cables uses, ported 1:1
player/src/ops/          op implementations, one per cables objName
player/src/mixer.rs      layers + cross-dissolve compositor
player/src/anim.rs       keyframe animation (Anim/AnimKey) + patch timer (CABLES.Timer)
player/src/fonts.rs      font lookup by family/weight + canvas-like text measure/fill
player/src/image.rs      image decoding (zune)
player/shaders/          shader sources copied unchanged from cables (MIT)
conformance/lib/         Chrome driver, static server, op bundler, frame protocol, image comparison
conformance/cases/       op cases + stress patches
```
