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
mise run challenges:fetch    # cables.gl monthly challenge patches (tag monthlychallenge, pinned in corpus/challenges.json)
mise run conformance     # reference frames, native frames, report -> out/report/index.html
                         # steps: conformance:reference / :native / :report; all take --suite ops|corpus, --only <id>
mise run bench           # frame times, JS vs native -> out/bench/results.html
mise run conformance:mixer   # cross-dissolve check + out/mixer/demo.mp4
```

Requirements: Node 22 and Rust (stable), both via mise. `mise run deps` pins the rest: Chrome for Testing for the
reference side (`CHROME` overrides it), and on macOS a prebuilt ANGLE (Metal) for the player's EGL/GLES 3, which
`player:build` copies next to the binary. Linux uses Mesa's EGL. `CABLES_EGL` / `CABLES_GLES` override the library paths.
Video files (VideoTexture_v4) are decoded with the system's FFmpeg (macOS `brew install ffmpeg`, Linux the `libav*-dev`
packages); `cargo build --no-default-features --features syphon,decklink,live` builds without it.

## How conformance works

Four suites, three of them run on the original cables runtime ("old") and the native player ("new"):

1. **Op cases** (`conformance/cases/index.ts`, also saved as plain patch files in `conformance/cases/patches/`).
   These are small patches that each test one feature or one semantic detail. The reference is the *current* cables runtime, loaded straight from the git checkout. It runs as native ES modules, and a small server stands in for webpack's raw-loader, so neither npm nor webpack is needed.
2. **Corpus** (`corpus/exports.json`): real exports from public GitHub repos. Each one is rendered by the cables runtime it was exported with (2018 to 2025), so old patches are judged against the version they were made for.
3. **Monthly challenges** (`corpus/challenges.json`): public cables.gl patches tagged `monthlychallenge` (https://blog.cables.gl/monthly-challenge/), made with current cables, fetched from the public project API with their assets and pinned at their `updated` time. The reference is the current runtime, as for the op cases. Patch-specific ops (`Ops.Patch.*`) and extensions are listed as unsupported.
4. **Shaders** (`conformance/shaders/<id>/`): ISF and Shadertoy shaders (a `.fs` or `image.glsl`, its pictures,
   optional `case.json` with `frames` and `params`). There is no official ISF or Shadertoy runtime to run, so the
   reference is our own WebGL2 page (`conformance/shader-ref/`, written from the ISF spec, in Chrome under the same
   frame protocol); the native side is `cables-native render --patch <shader>` (`--params`). Audio inputs are
   silent on both sides; DATE is the wall clock (cases do not use it).

Both runtimes follow the same frame protocol: a virtual clock, seeded `Math.random` and fixed frames (see [PROTOCOL.md](PROTOCOL.md)). The report scores each frame with SSIM and the share of pixels that differ.
Any player that implements the CLI contract in PROTOCOL.md can be measured, so a C++ or Zig player could be compared against the same references.

To add an op: port it to `player/crates/cables-core/src/ops/`, register it in `ops/mod.rs`, add a case to `conformance/cases/index.ts`, then run `mise r conformance --suite ops`.

## Status (12 December 2026)

**Latest run (macOS, ANGLE on Metal):** 340 op cases: 316 match, 19 close, 5 differ; 656 op types registered
(video-texture-v4-still matches). The 5 that differ render the same with the player of 11 December (not a
regression): materials-lambert-v2, geomtex-sphere-order-texcoords, text-texture-v5-manual-wrap,
fxuv-repeat-mul-rotate-mul, gl-arraytotexture-colorpick.
Shaders suite (ISF / Shadertoy): 12 cases, 12 match.
Corpus: 8 match, 5 close, 9 differ, 2 blank, 1 missing. Challenges: 1 match, 4 close, 14 differ, 4 blank.
Earlier counts: Corpus: 25 patches, 13 with every op supported, 253 of 532 op types in use ported; 7 match, 4 close (phobia-poster
was a blank-vs-blank match; see TODO).
Round 5 added Ops.Math.Math, Mouse_v3, BasicMaterial_v2, RandomCluster, ImageCompose Gradient_v2 and Noise.Noise_v2
(with the `CGL.RANDOM_TEX` shader lib), and Ops.Gl.Meshes.Rectangle_v4 (old name); then ImageCompose_v2/v3, Rectangle_v2, Sphere_v2, MathExpression,
DepthTest, AspectRatio and WebP textures; the 12 `r5-*` cases still need references.
Challenges round: Orthogonal_v2, LayerSequence, GradientTexture, ImageCompose.MultiDrawImage, Math.Pow,
TriggerRandomNumber_v3, Ui.Routing.RouteObject, Ui.VizLogger, and textures/opacity/defines for BasicMaterial_v3
(it ignored its texture ports before); then HexToRGB_v2, SwitchString, RouteNumber, TriggerOnChangeNumber_v2 and
TriggerOnCanvasResize (completing logo-palette); 377 op types registered. Their op cases match (SSIM 1.000) except
math-triggerrandomnumber-v3 (close, Math.random order). Monthly challenges: 23 patches, 4 with every op supported
(orange-parade matches); 2 match, 1 close, 9 differ, 10 had no reference because their patch ops (`Ops.Patch.*`) are
not in the checkout: `challenges:fetch` now stores their code from the project's `projectops.js` (`extraOps` in
patch.json) and the reference bundles it. sticker-design-less-gpu-heavy is a feedback loop (Sharpen 2000, ScaleTexture
1.02, threshold gradient): frame 1 matches, later frames diverge chaotically from GPU precision differences.
Report verdict **blank**: a corpus or challenge patch whose reference frames are all one flat colour tests nothing,
so it no longer counts as a match. Four challenges and two corpus patches were blank. Some were waiting for a
PlayButton click, so the reference now clicks `.playButton` elements after loading (only patches with a PlayButton
are fingerprinted with that). Others wait for a webcam or Rapier physics.
Second challenges round, 417 op types registered: SwitchNumber, LFO_v3, Array3, ArrayLength_v2, Array.Math.ArrayMultiply,
Multiply3Numbers, Sphere_v3, TriggerIfIncreased/Decreased, String_v3, VizNumberBar/VizBool/VizArrayTable_v2,
VarTriggerNumber, PlayButton (clicked from the first frame), Perspective, LookatCamera, RouteTrigger, SwitchObject,
WindowHasFocus, PreviousNumberStore, ArraySum, ArrayPack3/Unpack3, MapRangeArray. Cases: challenges-small-ops,
challenges-small-ops-2, challenges-sphere-v3, challenges-playbutton, challenges-perspective-lookat (references pending).
WebAudio ops are not ported: in the reference, audio plays on the wall clock, so frames that depend on it can't be reproduced.
Math round: 46 Ops.Math ops on a generic op type (`ops/mathx.rs`: ports in creation order, one closure for all events); cases math-probes-1/2 (a grid of squares, one per op; `probeCase` in cases/index.ts). Not ported: Accumulator and Speed (wall clock), RandomNumbers_v4 (multi port), and the larger ones (PerlinNoise_v3, DeltaSum, PowerOfTwoSize, GaussianRandomArray, RandomNumbersFromString, TriggerMathExpression, Array3MultiplyMatrix, Array3To2dProjection, MercatorCoordsArray).

Array round 1: 39 small Ops.Array ops on number arrays (`ops/arraysx.rs`; JavaScript holes are NaN), case array-probes-1. WebAudio: live input with FFT (AudioInput_v2/v3, Gain, AudioOutput_v2, AudioAnalyzer_v2), case webaudio-silent-chain. Round 2 (case array-probes-2): Array4, ArrayContains (old), ArraySetNumber, GateArray_v2, ArraySin, ArrayPack3Simple, Array2To3, Array4SetNumber, InterpolateNumbersArray3, Array3Sum, Math.RandomNumbers_v3.

Gl round 1: 26 small matrix and state ops (`ops/glmatrix.rs`): Coordinates, TranslateView, ResetTransform, Identity, IdentityViewMatrix, InvertMatrix, Get{View,Model,Projection}Matrix, TransformMul, Multiply{Model,View}Matrix, MultiplyProjectionMatrix_v2, CameraPosition, GetMatrixTranslation/Scaling, Shear, ScaleXYZViewMatrix, Billboard; FaceCulling_v2, BlendMode, GlBlendFunc, ColorMask, ViewPortSize, OverwriteViewportSize, CanvasInfo_v3 (cgl now has cables' full blend mode and cull face stacks). Cases gl-matrix-ops, gl-state-ops. Random numbers: only op code draws from the seeded Math.random (the reference gives cables' uuids their own generator, HARNESS_VERSION 2); `play` seeds from the clock, `--seed n` fixes it.

Round after that: Meshes.Grid, RenderGeometry_v2, SimpleSpline_v2, ArrayToTexture_v2, Shader.CustomShader_v2 (uniform ports from the GLSL, created in onLoadedValueSet), ValidTexture, TextureColorPick (value one frame later, like cables' fenced PixelReader), ShaderEffects.ColorArea_v5, TriggerLimiter, MonoFlop, LoadingStatus_v2, UIMode, AssetPathURL, GaussianRandomArray, Date.DateAndTime (virtual Date.now in renders, wall clock in `play`; no case: the reference page runs its setTimeout on real time). Cases gl-grid-rendergeometry, gl-simplespline-v2, gl-arraytotexture-colorpick, shadereffects-colorarea-v5, shader-customshader-v2, gl-validtexture, patch-misc-ops. The engine now has cables' temp texture (stripes). Animated noise reads patch.freeTimer (was the clock); cables' random texture (GLSL cgl_random) gets its own generator on both sides (HARNESS_VERSION 3).

Multi-ports (inMultiPort2 / outMultiPort2: sub-ports `<name>_<i>`, count from the file's multiPortNum, `Builder::multi_port2`, `ops/multiport.rs`): And_v2, Or_v2, OrNumber_v3, OrString_v2, SumMultiPort_v2, Switch{Number,String,Array}MultiPort_v2, Concat_v3, NumbersToArrayMultiPort_v2, ArrayMergeMultiPort, SequenceMultiPort_v2, RouteTrigger_v2, NumberByTriggerMultiPort_v2, RandomNumbers_v4. Also BoolToNumber_v2, BoolToString, BoolByTrigger, OrNumber, Accumulator, StringToNumber, Uppercase_v2, ArrayLength, ArrayUnique, ArrayPack, ArrayPack4, SmoothArray. Cases multiport-probes, logic-probes-3 (`PatchBuilder.multiPort`, probe `multi` / `via`).

Also TriggerCounterLoop, TriggerOnChangeArray, RandomString_v2, UUID (own id generator, no Math.random draws), StringLength_v2, ArrayRandomSelection, Array3RandomSelection, Array3Iterator, RandomNumbersArray_v3, InterpolateArrays (logic-probes-3, multiport-triggers); TransformGeometry (v1, v2), RectangleFrame_v2, SubdivideArray3_v2 (`ops/geomops.rs`, case geometry-ops-2).

Corpus round: the player runs the reference's load frames (`--load-frames`, meta.json loadFrames; fixed drumcode-scene3 frame 1, patch-misc-ops); images with an embedded ICC profile are converted to sRGB like Chrome (moxcms; macOS screenshots carry Display P3); InteractiveRectangle_v2 (draws, reports its bounds; no pointer). Old export-only ops (conformance/legacy-ops): IteratorArray3, SetNumberOnTrigger, ToggleBoolValue, StringOld2New, ArrayChangedTrigger, Split_v2, Gl.Meshes.Rectangle (v1), TextureEffects.PolarCoords, CircleTexture_v2, Noise.FBMNoise; plus ArrayLogic. ayb-button 0.15 → 0.98/1.0, ayb-drawer 0.15 → 0.99/1.0 (CPU-rendered check). Cases legacy-polarcoords-circle, legacy-circle-v2-warn-fbmnoise, legacy-rectangle-v1, legacy-value-probes. Next: Rectangle v1 sets its geometry at construction (RenderGeometry draws it; kaleidoscope-maxipe was black, now 0.74 on a CPU check); SwitchNumberOnTrigger, ValueChangedTrigger, TriggerBoolean, Array1To3 (export-only), BoolToNumber, ArrayPack2, ArrayLogicArray, Sidebar.Toggle_v3 (cases legacy-value-probes-2, legacy-value-changed-trigger). vars-array-getset: VarGetArray v1 reads its own variable (cables drops listeners by id prefix, see HANDOFF.md). Timers run on the virtual clock on both sides (HARNESS_VERSION 4): Interval, DelayedTrigger, MonoFlop, DateAndTime use `Engine::timeout_due`; DateAndTime has a case again (date-and-time). MainLoop FPS Limit skips frames like cables' render loop (sticker-design: feedback loop ran twice as often natively). RouteTrigger, RouteArray, SwitchTrigger, IfFalseThen_v2, LeftPad_v2, GateString, ArrayMathArray, DateDifference, DelayedNumber (cases patch-ops-probes-4, trigger-routing-2, mainloop-fps-limit). ShaderEffects.FresnelGlow, TransformTextureCoordinates (generic SimpleModifier op; case shadereffects-fresnel-texcoords). WireframeMaterial_v2 (case materials-wireframe-v2). ForceCanvasSize (passes through and computes its outputs; the player renders at the output size, which in conformance is the reference's forced size), Ui.VizTrigger, Ui.VizGraph (case force-canvas-size). Graphics.Meshes.Circle_v3, Gl.Meshes.Sphere_v3 (export-only name of Sphere_v3; case circle-v3-sphere-v3). Matrix.Camera_v2 (Camera plus Identity; case gl2-camera-v2). Array.StringToArray_v3 (Auto type: an array with any non-numeric item becomes a string array), Array.Array1toX_v2, Math.DeltaSum (rubberband release on a timer), Math.PerlinNoise_v2 (case patch-ops-probes-5). Shader.PointMaterial_v3/_v4 (case points-material-v3-v4). Graphics.Geometry.ScaleGeometry (case geometry-scale).
PBR round (650 op types registered): Ops.Gl.Pbr.PbrEnvironmentLight (BRDF LUT, diffuse irradiance and pre-filtered
specular cubemaps from an RGBE equirect map, captured once; cube textures and `copyTexImage2D` per mip level, `ops/pbr.rs`)
and PbrMaterial v1/v2/v3 (one port: the light stack rebuilds the shader per light type, default light at the camera,
`cgl.tempData.pbrEnvStack`). Cases pbr-default-light, pbr-environment (asset env.rgbe.png, tools/rgbe-env-asset.ts),
pbr-lights (references pending). glTF: GltfGeometry, GltfSetMaterial (material ops' "Shader" outputs are
shader objects now) and GltfScene_v4's "Use Material Properties"; cases gltf-material-properties, gltf-geometry. GltfTexture (v1, images from the BIN chunk, synchronous here; case
gltf-texture compares frames 30/60 only, the browser decodes asynchronously) with the asset gltf-textured.glb. References and native renders are now keyed on the assets a patch names, not the whole
assets folder (reference KEY_SCHEME 3; existing references are adopted).
GltfScene_v5: the materials bind to the current shader's materialPropUniforms (factors, the images loaded from the
BIN chunk, depth/cull states) and v5's tangent handling. EXT_mesh_gpu_instancing (an instMat module around the draw; case
gltf-v5-instancing, asset gltf-instanced.glb from tools/gltf-instanced-asset.ts). Node orders from `data` (case gltf-v5-node-order,
asset gltf-ordered.glb). Not ported yet: "Free Memory" (memory only), material variants. GltfTexture_v2 outputs the scene's loaded images. Cases gltf-v5-materials, gltf-texture-v2.
glTF node animations (v4/v5): translation/rotation/scale tracks as cables Anims (LINEAR with quaternion slerp,
STEP, CUBICSPLINE), "Animation" selects an action, case gltf-animation, asset gltf-animated.glb (tools/gltf-animated-asset.ts).
Morph targets (v4 and v5 texture layouts, animated weights; v5 without weights draws the plain mesh, where
cables' shader would not compile; open: a second v4 node sharing the morphed mesh without weights of its own
is not drawn in the browser but is drawn here, so the case hides it): case gltf-morph-targets, asset gltf-morph.glb (tools/gltf-morph-asset.ts).
Skins (GltfSkin: joint absMat * inverse bind matrix per bone, mat4[] uniform, identity model matrix while
the mesh draws): case gltf-skin, asset gltf-skin.glb (tools/gltf-skin-asset.ts).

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
- **From a cables.gl URL, live:** `mise r play:url -- https://cables.gl/p/<id> [-- <play flags>]` fetches a public patch (ops, assets, patch-op code) into `.corpus/url/<id>/` and plays it with `--watch`; it polls cables.gl every 3 s (`--poll`), and after a save in the editor the player swaps in the new version (`--no-live` turns this off). `play --watch` alone reloads any patch file when it changes; a file that does not load keeps the running patch.
- **Live control from a browser:** `play --control [port]` (default 127.0.0.1:9123) opens a WebSocket; a browser page running cables drives the native renderer through `bridge/native-bridge.js`. Two ways: (1) the **same patch** in the browser: its sidebar (sliders, toggles, buttons, …) is forwarded per op id + port name, and with mode `all` also parameter edits; (2) a **separate control patch**: its variables (`Ops.Vars.VarSet*`) are forwarded by name and the render patch reads them with `VarGet*` (mode `vars`). For an exported patch: `mise r bridge:serve -- <export dir> [--pause] [--mode vars]` and open the printed URL; in the cables.gl editor paste `bridge/native-bridge.js` into the DevTools console (with `mise r play:url` the editor's saves also reload the patch). Messages: PROTOCOL.md.
- **Live audio input:** `play --audio-in "<device name part>[:<channels>]"` (`mise r audio:list` lists inputs; channels count from 1, e.g. `:1-2`, default all, averaged) feeds Ops.WebAudio.AudioInput_v2/v3, which open on load (no Start click in a player). Gain, AudioOutput_v2 (no sound out) and AudioAnalyzer_v2 (Chrome's AnalyserNode: Blackman window, smoothing, dB to bytes) are ported. Without `--audio-in` the device named in the op is used if present, else the system default. `render` never opens a device (silence, like the reference page); Linux builds need ALSA headers (`libasound2-dev`).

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

## Live switcher (ATEM-style)

```sh
cables-native live --folder shows/x [--decklink ... | --syphon name] [--rate 1.0]   # one bus
cables-native live --show shows/neoscon                                              # the MEs and outputs of show.json
mise r player:play --folder shows/x | --show shows/neoscon                           # the same through mise
mise r player:play --demo               # demo show on shows/neoscon
```

`shows/neoscon` holds the LED wall scenes ported from the openrndr show (openrndr-neosconviz; `mise r show:neoscon`
regenerates it): the 11 tixy formulas and 13 Shadertoy projects (8 of them listening to the microphone through
Shadertoy's 512×2 audio texture: AudioInput_v3 → AudioAnalyzer_v2 → ArrayToTexture_v2), each a cables patch. A scene
renders into a texture (RenderToTexture_v3 → CustomShader_v2 → FullscreenRectangle_v2) and a "post" shader draws it
with openrndr's mirror (the middle panel on all three) and kaleidoscope (`segments`, 0 = off). bpm, colours, `param1`
and the audio sensitivities are ports on the scene's shader op; the tixy colours follow the sound like in openrndr
(shade1: level around 100 Hz, shade2: beat onset). Run with `--audio-in` to choose the input. The `key-*` patches are the
logo and text layers as sources for the downstream keys (transparent MainLoop_v2; an image per 256 px panel with ports
for size, position, panel and opacity; the text in Source Code Pro Bold, `text` on its TextTexture_v6). `key-smoke` is
openrndr's smoke layer: the fluid simulation "Chimera's Breath" (four float RenderToTexture_v3 passes with blending off,
D's last frame through CopyTexture_v3), keyed by its brightness. `key-video-drop` is the video layer: DROP.mov through VideoTexture_v4, on every
panel, keyed by its brightness.

`shows/bauchbinde` (`mise r show:bauchbinde` regenerates it) holds lower thirds (Bauchbinden) for the downstream keys on
a 1920×1080 bus (`mise r player:play --show shows/bauchbinde`): three in the NeosCon look (navy bar wiping in, a line
the name rises out of, text with a soft shadow; Source Code Pro) and three neutral ones (classic two-bar TV, an accent
block the texts slide out of, a full-width news bar; Arial), plus two backgrounds to key them over. Each is a
transparent patch: two TextTexture_v6 ops draw the name and the role, which are the patch variables `name` and `role`
(VarSetString_v2 → VarGetString → the `text` port), so the SEL strip shows them as text fields: there is no speaker
list, the operator types the next speaker's name. A text field applies while typing when the patch is not on air (PVW,
a key off) and on Enter when it is, so half-typed names never go out; presets store the texts like any control. One
shader lays the texts out and animates them in; its colours (`// color`) and plate opacity are SEL controls too. Since a key restarts when it goes on air, the
animation plays each time; it goes off with the key's cut or fade.

`shows/neoscon-live` is the NeosCon show in one switcher: ME **LED** (768×256, the LED wall over HDMI, display 1
fullscreen) and ME **STAGE** (1920×1080, two keys). Its groups: *LED effects* (`led` → `shows/neoscon`), *Big screen*
(`bigscreen`: ISF shaders made for large screens, each with controls: `01-neoscon-flow`, the slowly moving NeosCon
background in the NeosCon colours, and the demos aurora, bokeh, light rays, liquid marble, horizon grid) and *Lower
thirds* (`lowerthirds` → `shows/bauchbinde/video`, restart on take); `led` and `lowerthirds` are symlinks, so a patch
edited there is the same file as in its own show. STAGE goes out on DeckLink as the background alone (`clean`, one
connector, no key) and the keys as fill + key (`keys`), so a hardware vision mixer can put the camera picture between
them. The device numbers in show.json (0, 1) are placeholders for the show machine's cards.

`tutorial/` is a tutorial on show visuals with cables (English, for the team): fourteen lessons on slow and fast
dynamics, audio reactivity, dark rooms, LED walls, keyed lower thirds / logos with keyframes, doing the work on the GPU (each lesson says what it costs where; lesson 13 draws 2000 dots by Repeat, instancing and a shader) and playing with the NeosCon and Sandstorm logos (dots, light, dissolve, a sponsor loop). Each lesson is a patch
in the show `tutorial/show` (`cables-native live --show tutorial/show`; generated by `mise r tutorial:show` from
`tools/tutorial-show.ts`, with comments in the patch) and a page in `tutorial/guide/`; the pictures are rendered by the
player (`mise r tutorial:stills`). Start at `tutorial/README.md`.

Switches between patches (one folder per patch, holding its `patch.json` and assets) like a Blackmagic ATEM: PVW (cued, already running) and PGM (on air), **CUT**, **AUTO** (dissolve at the transition rate;
afterwards the old program sits in PVW), a **PGM button** puts its patch on air directly and leaves PVW as it is (no tied keys; the patch on preview may be on both rows), **FTB** (fades the program, and with it the key, to black; on the web page a long press, 0.6 s).

**Sources: one pool for the show.** The patches are in **groups**, each a folder of the show (its subfolders are the
patches; `--folder` is one group). Every ME takes any patch of any group. A patch's id is its folder below the show
(`video/03-lt-neoscon-bar`). Any patch can go on any row (PVW, PGM, the key layers); which buttons the page shows is set there, by default `key-…` /
`lt-…` patches on the key rows and the others on PVW / PGM. **Restart on take** is per patch: on preview the patch runs (you see it), and
a fresh copy loads in the background and waits at its first frame; the take puts that copy on air, so the patch
starts from the beginning there (a lower third animates in each time). The same for a key's source while the key is
off air. It costs a second instance of the patch while it waits (not rendering, it holds its first frame). Set per patch on
the web page (setup, ⚙), else per group (`"restart": true`), else on for `key-…` / `lt-…` patches and off for the
others (`--restart-at-take`: those too). A patch used by two MEs of the same size renders once (one source, read by both), at the show clock.

**The show clock.** One tick per show frame for every ME. The ME with a DeckLink output drives it (the card's clock),
else, with one ME, that ME, else an internal clock at the show's `fps`; `"clock"` in show.json (an ME's name or
`"internal"`) or `--clock` sets it. The other MEs render at each tick instead of keeping their own pace, so their
outputs stay in step.

**MEs (buses) and routing.** A show can have several MEs (called buses before), each with its own PGM/PVW, key
layers, frame size and render thread (its own GL context, sharing textures with the UI thread), e.g. the LED wall
over HDMI and the video ME over DeckLink. Every ME sends **feeds**: `program` (everything), `clean` (the PGM/PVW
mix without the keys), `dsk1`, `dsk2`, … (one key layer alone, on transparent) and `keys` (all, on transparent).
Every output takes one feed of one ME, like an ATEM's aux outputs, and fades with FTB or not (`ftb`). So one ME on
one DeckLink card can send the background clean on one SDI and the lower thirds as fill + key on two others, with
one set of patches and one PVW/PGM. `<show>/show.json`:

```json
{"fps": 50, "clock": "VIDEO",
"groups": [
  {"name": "Wall scenes", "folder": "led"},
  {"name": "Lower thirds", "folder": "video", "restart": true}
],
"mes": [
  {"name": "LED", "width": 768, "height": 256, "window": {"display": 1, "fullscreen": true}},
  {"name": "VIDEO", "width": 1920, "height": 1080, "keys": 2}
],
"outputs": [
  {"decklink": "<device>:1080p50:fill",    "me": "VIDEO", "feed": "clean"},
  {"decklink": "<device>:1080p50:fillkey", "me": "VIDEO", "feed": "keys", "ftb": false},
  {"window": true, "me": "LED", "feed": "program"}
]}
```

`decklink` is a `--decklink` spec (device, mode, `fill` | `key` | `fillkey` | `internal`), or `"syphon": "<name>"`,
or `"png": "<dir>", "frames": [n, ...]` (tests); `window` sets what the ME's output window shows (default: program).
Other ME fields: `width`, `height`, `keys` (key layers, default 2, at most 8); `window` opens the ME's output window
at start. An older show.json still loads: an ME's `"folder"` (without `"groups"`) becomes a group, `"buses"` is
read as `"mes"`, an ME's own `"decklink"` / `"syphon"` are program feeds.

The **Outputs page** (`/outputs`, linked at the top of the control page) shows the MEs with their feeds and every
output, with a line from feed to output (dashed: does not fade with FTB) and each DeckLink output's connectors (fill,
key). Tap an output, then the feed it should show; DeckLink mode and signal, FTB and adding or removing outputs are
on the output's card. Nothing changes until **apply**, which lists the changes (and which DeckLink outputs restart:
when an ME's set of DeckLink outputs changes, all of them reopen together so they stay in sync, black for about a
second) and asks first. Applied changes go live at once: a feed or FTB change switches on the next frame without
reopening anything, a device can move to another ME. With `--show` the routing is saved in show.json (`outputs`; an
ME's older decklink / syphon fields are removed then).

**Smooth program output.** Every patch renders on a thread (and GL context) of its own; the bus only mixes the
newest frames (GPU fences, no CPU waits) and presents its outputs, the output window (HDMI) included, from its own
thread: with vsync the display paces the bus, with DeckLink the card does, else `fps` (an ME that does not drive the
show clock follows its ticks). So cueing, a hot cut, a save in the editor or restart on take load in the background (the old patch stays until the new one is ready)
and never stop the program, and the multiview / web page cannot hold it up. When the bus falls behind, the
preview renders only every 4th frame (not during AUTO), and so do off-air keys. Late frames (over 1.5 frame periods)
are counted on the web page and logged once a second with the stages of the busiest frame.

**Where the time goes.** Each ME measures its frame in stages (`timing.rs`): waiting for the show clock, waiting
for its GPU turn (serialized GL: the sources render meanwhile), commands, sources (loads put in place, frames
asked for), mix, outputs (a DeckLink card's full queue waits here), the output window's swap (vsync), the copy for
the multiview, and pacing. The web page draws them per ME as one bar against the frame period (mean of the last
second, a white tick at the busiest frame, red when frames were late), with ms per stage below. Each patch button
shows the patch's CPU ms per frame as a thin bar against the period (green, yellow over 40 %, red over 75 %) and its
frames per second when it renders less than every frame. Where the GPU can time itself (timer queries; ANGLE/Metal
can), GPU ms are shown too: per patch, and per ME for mix, outputs and the multiview copy; the patch bar uses the
larger of CPU and GPU. GPU time is sampled (one frame in 8 per source and ME, never waited for: results are read a
frame or two later), so it adds no latency; `CN_GPU_TIMING=0` turns it off. `mise r gpu:probe [--patch <p>]`
checks a machine: whether its timer queries work, a test shader and a patch timed with a query, a fence and
glFinish, and what a query costs.

**Render size.** In setup (⚙) a patch can render at half or a quarter of the ME's size (a quarter: 1/16 of the
pixels, for heavy shaders): it is scaled up smoothly (bilinear) into its full-size output, optionally with a fine
noise (dither) so soft gradients show no steps. The MEs, keys and outputs see a full-size picture as before. A change
loads the patch again at the new size wherever it is (also on air). Saved in layout.json (`"scale"`).

**Frame rate caps.** In setup (⚙) each patch can be capped (every frame, 30, 15, 10, 5, 2, 1 a second): it renders at
most that often, e.g. a slow background behind the lower thirds, and leaves the GPU to what moves. Between renders
it **crossfades** from the previous render to the newest (the default) or holds the last frame (smooth for slow pictures, one
interval behind; a cheap blend per frame instead of the whole patch). Saved in layout.json (`"cap"`). On ANGLE's
OpenGL backend (no Metal, e.g. software rendering) contexts used from several threads break, so there the threads
take turns on the GPU (logged at start; `CN_GL_SERIAL=1|0` forces it on or off).

**Operating it: the web page.** The switcher prints `control: http://<name>.local:8600/?pin=1234` (and the same
with the LAN address): open it in a browser or on an iPad and bookmark it. The PIN is in the address, kept in a
cookie, and the same on every start: a random one the first time, remembered in `~/.config/cables-native/switcher-pin`;
`--pin` sets it (and remembers it). `--web <port|host:port>` moves the page, `--no-web` turns it off. The page talks to the switcher over a WebSocket (its own port, named in the page): the state is pushed when it changes, actions go the other way without a request each (while the socket is down it polls `/api/state`). One row per ME (tap to make it active), with its frame timing bar (the axis runs to 1.5 frame periods; the red line is one frame at the ME's rate, work past it drops frames; white: the busiest frame of the last second), then one grid for the active ME: every patch is a column (the groups side by side, each under a band with its name), with a button on every row, like an ATEM from top to bottom: KEY 1..n (tap: arm the key with it, see key layers), PGM (tap: straight on air) and PVW (tap: cue). No live pictures (tally only). Beside the grid: CUT / AUTO / FTB (long press), the rate, the key layers (source, armed / on air, level, rate), demo, the output window, and the log. **setup**: tap a button to show or hide it on this ME (PVW and PGM together; hidden buttons leave a gap, so a patch keeps its column; a patch with no visible button is left out); drag a column by its handle ⠿ (a ghost follows, a yellow line shows where it lands) within its group; ⚙ opens the patch's settings: restart on take, the frame rate cap (crossfade or hold in between), its cost, the editor link. By default `key-…` / `lt-…` patches show on the key rows and the others on PVW / PGM. Order, visibility (per ME, or for every ME), restart and caps are saved in `<show>/layout.json` (version 3; earlier layouts are converted: scene / key roles become visibility, an ME's stars the visibility of its rows). Keys 1-9 on the page cue the visible PVW buttons in page order. Tally only: the picture is on the show machine, where the
multiview window (above other windows, no title bar: drag it anywhere to move it) has one row per bus (PVW with a green tally next to PGM in red; the active bus marked yellow on
the left). Keys in the windows act on the active bus: Tab next bus, ↑↓ select, Enter or 1-9 cue, Ctrl+1-9 straight
on air (a hot cut), Space AUTO, C CUT, B FTB, +/- rate, E edit in the browser, D demo, P snapshot, S rescan, O output window, F its fullscreen, T multiview always on top (on by default, `--no-on-top`; also in the control page), Q twice to quit. The
terminal shows the log; Ctrl+C quits.

Demo mode: `--demo` runs a looping show on every bus (cue next, AUTO, every third take a CUT, FTB after each
round); any operator action on a bus ends it there. `--demo "0.5:snap 1:space 2:3 2.5:c 3:b 3.5:tab 4:snap"` plays
that script once instead (seconds:key; `snap` writes the multiview to `--snap <dir>`). With `--no-window --seconds 6`
this is the switcher's test without a display. Downstream keys in a script: `dsk1-src-4` (patch 4 as DSK 1's source),
`dsk1-cut`, `dsk1-auto`, `dsk2-tie`.

**Key layers (downstream keys; `keys` per ME, default 2).** Any patch of the pool can be a key: it lies over the program after the PREVIEW/PROGRAM
mix, keyed by its alpha (cables' MainLoop with **Transparent** on; what it draws over the transparent clear is the
key). On the web page a tap on a KEY button arms the key with that patch (TIE: it goes on, or off, with the next CUT or
AUTO, fading with the transition; the tie is used up then); tapped again it is disarmed (a plain button again). While armed or on air the
button shows two halves: armed "✕ disarm" | "TO PGM" (fades it in now at the key's rate − / +, rate 0 cuts), on air
"off with take" | "OFF". In the windows and scripts: ON AIR, AUTO, TIE as before. FTB fades the keys too. The preview shows the program as the next take leaves it: the
keys that stay on, the tied ones switched. A key patch runs on its own thread like the others and reloads on save.
A key restarts on take by default (`key-…` / `lt-…`): it starts from its first frame each time it goes on air (see
restart on take above), so an animated key such as a lower third plays its way in every time.

**Out animations.** A key patch can animate itself out instead of being faded: it sets the number variable
`outSeconds` (Ops.Vars.VarSetNumber, e.g. 0.8: how long its out animation takes) and reads `onAir`
(Ops.Vars.VarGetNumber). Going off with AUTO, OFF or a take, the switcher sets `onAir` to 0, leaves the key fully up
for `outSeconds` while the patch animates out, then takes it away. Going on it sets `onAir` to 1 again (the in
animation itself comes from restart on take). A patch without `outSeconds` fades at the key's rate; the windows'
ON AIR (DSK CUT) stays a hard cut.

**SEL: a patch's controls.** Each column has a SEL button above its rows (as on a mixing desk), and pressing one of its PVW, PGM or key buttons selects it too; the selected patch's
controls show in a strip under the grid: an ISF shader's inputs (sliders, toggles, choices, colour, XY), a cables
patch's number / bool / string variables and the uniforms of its CustomShaders that nothing in the patch
drives (unlinked: float, int, bool, vec2 as XY, vec3/vec4 with "col" in the name as a colour; once it has run). A
uniform's line comment sets its slider range or hides it: `UNI float speed; // range 0 4`, `// hidden`, `// color`.
Shaders declaring the same uniform (passes of one effect) share one control. Two number controls named `<prefix>X` and
`<prefix>Y` (posX / posY, variables or uniforms) are one XY control, and XY controls are a pad in the ME's aspect (y
up, as in a shader; double-tap: default). A cables patch's image files (the File port of Texture_v2 / v3, unlinked)
are image controls: thumbnails of the images in the patch's folder and in the show's `images/` folder, plus an upload
button that stores a PNG / JPEG / WebP from the iPad in `images/` (value `show:images/<name>`). A change is live at once wherever the patch runs (PVW,
PGM, a key) and every new copy starts with it. Per patch: 8 preset slots (tap recalls, hold 0.6 s stores), reset (the
defaults), 🎲 (new floats, colours and points within their ranges; toggles and choices stay). Values and presets are
saved in layout.json (`"params"`, `"presets"`), half a second after the last change.

**Shaders as sources.** A source folder can hold a shader instead of a cables patch (`source::content_file`: the
first of `patch.json`, `image.glsl`, `*.fs`):

- **ISF** (`<name>.fs`, optional `<name>.vs`; the format of VDMX, HeavyM and the ISF editor, crate
  `player/crates/isf`): inputs event, bool, long, float, point2D, color (the shader's controls), image (a picture
  in the folder named after the input, `<input>.png`/.jpg/.webp), audio and audioFFT (the machine's audio input);
  IMPORTED pictures; several PASSES with targets, PERSISTENT and FLOAT buffers, sizes as expressions
  (`"$WIDTH/2"`); TIME, TIMEDELTA, RENDERSIZE, PASSINDEX, FRAMEINDEX, DATE. The desktop GLSL (gl_FragColor,
  texture2D, varying) is translated to GLSL ES 3.00.
- **Shadertoy** (`image.glsl`: the Image tab's code with `mainImage`, crate `player/crates/shadertoy`, runs on the ISF
  renderer): iResolution, iTime, iTimeDelta, iFrame, iFrameRate, iDate, iMouse (0), iChannel0-3 from
  `iChannel0.png` … in the folder, iChannelResolution. One pass; Buffer A-D and the Common tab are not supported yet.

`shows/shaders/` has one of each (`cables-native live --folder shows/shaders`). Compile errors show as the
source's note. A saved shader file (or a changed picture, a .vs) reloads it where it is, as a save in the editor does: on
PVW at once, on air only with "reload on air after save"; a version that does not compile leaves the running one. Shaders have no editor link. A source's content sits behind `cables_core::content::Content`
(frame, params, set_param, number, log, note); a cables patch's number / bool / string variables are its params
too (but `onAir`, `outSeconds` and names starting with `_`).

### Editing patches: the cables editor in the switcher

The editor's preferences are kept in `~/.config/cables-native/editor-settings.json` (its intro tour counts as done).

```sh
mise run editor:setup      # once: fetches cables_dev, cables, cables_ui (pinned) into .deps/editor and runs their npm build
mise r player:play --show shows/neoscon       # the switcher; prints the control page's address
```

The switcher's web page also serves cables' own editor (cables_ui, the same UI as cables.gl and cables standalone),
no Electron and no Node at show time: the `edit` label on a patch in the control page, or E in the multiview,
opens that patch (or open `/edit` and pick one). The backend (`player/src/editor`) answers the editor's TalkerAPI
commands from the show folder, like cables standalone does from its project files: `patch.json` is read and
written in place (with `objName` on every op, which the native player loads by), op docs and op code come from the
pinned cables checkout, the patch folder is the asset folder, a screenshot saved in the editor becomes the patch's
picture in the control page. Saving reloads the patch on its bus, on PVW and also when it is on air ("reload on air after save" in the
control page turns the latter off; `--no-edit-pgm` starts with it off). **Values live:** a value edited in the editor's parameter panel (slider, number, colour, text; unlinked, not
animated) reaches the patch's running copies at once, before the next save: on PVW, in a fresh copy waiting for the
take, in keys off air; on PGM and in keys on air only with "reload on air after save". Structure (ops, links) applies on
save. The page listens to cables_ui's `portValueEdited` / `paramsChangedUserInteraction` events (no patching of
`CABLES.Port`) and sends `nativeValue` (op id, port, value); a cables patch takes it as the param
`port/<op id>/<port>`. The op panel warns about ops the native player does not have. `--no-edit` turns the editor off. Custom JS
ops and op development are not part of it (the patches here use core ops only).

## Offline render: ProRes 4444 with alpha

```sh
mise run render:prores -- --patch p.json --out clip.mov --key key.mov --seconds 10 --fps 50 --width 1920 --height 1080
```

This renders the patch with the native player and encodes ProRes 4444 with an alpha plane (ffmpeg `prores_ks`, profile 4444, 12-bit 4:4:4:4), for players such as Blackmagic HyperDeck.
`--key` also writes the alpha as a separate grey clip, for setups that play fill and key from two decks or outputs.
The patch needs a transparent MainLoop (`Transparent` on), or alpha is 1 everywhere.
Colour is premultiplied by default, as cables blends it; `--alpha straight` un-premultiplies it. Which one your keyer expects is a setting on the hardware side.

## Live outputs

`play` feeds every output in `player/src/output.rs` after each frame; `--no-window` runs them without a window
(paced at `--fps`, `--seconds` to stop).

- **Window / HDMI:** `play [--fullscreen] [--display <n>]`, a window or borderless fullscreen on a chosen display.
- **Syphon (macOS):** `play --syphon "<name>"` publishes every frame as a Syphon server. The frame is blitted on the
  GPU into the server's IOSurface (ANGLE `EGL_ANGLE_iosurface_client_buffer`), no pixel readback. The Syphon core is
  vendored in `player/vendor/syphon` (BSD-2-Clause) and compiled by `build.rs` with the `cc` crate (feature
  `syphon`, on by default; no Xcode needed). Check it from a second process: `cables-native syphon-list`,
  `cables-native syphon-grab --server "<name>" --out frame.png`. Colours go out as the patch rendered them (WebGL
  canvas semantics, premultiplied alpha).

- **Blackmagic DeckLink (macOS, Linux):** `play --decklink <device>[:<mode>][:fill|key|fillkey|internal][:psf]`, repeatable (1080p goes out as true progressive; `:psf` sends segmented frames for equipment that needs them);
  `cables-native decklink-list` shows devices and modes (e.g. `--decklink 0:1080p50`, or a part of the device name).
  The render size follows the mode. Each frame is packed on the GPU into the card's format (8-bit YUV 4:2:2 without
  a keyer, half the bytes of BGRA; BGRA for the keyers; a key output gets the alpha as grey; src/pack.rs), read back
  asynchronously (ring of 3 pixel-pack buffers, 2 frames of latency, no GPU stall) and handed to a sender thread
  (one per group of outputs opened together, e.g. an ME) that schedules it after 3 frames of preroll. When the
  cards' queues are full the sender waits and so does the next frame, so with `--no-window` the card's clock paces
  the patch. Alpha:
  - `fill` (default): colour only.
  - `key`: alpha as grey. `--decklink A:1080p50:fill --decklink B:1080p50:key` = fill + key on two outputs (in sync
    only when the outputs are genlocked).
  - `fillkey`: the card's external keyer, fill and key on its two connectors from one frame (devices/profiles with
    external keying, see `decklink-list`). `internal`: the card's internal keyer.
  The SDK headers are vendored in `player/vendor/decklink` (`mise run decklink:sdk` updates them); the driver
  (Desktop Video) is loaded at run time, and without it `--decklink` reports that. Feature `decklink`, on by default.

Still to build:

- **Two displays, fill + key:** the same frame on two HDMI outputs, colour on one and alpha as grey on the other, for
  external keyers.

Alpha outputs need the patch rendered with a transparent MainLoop; the mixer still forces alpha to 1 (per-output
option to do).

## Dependencies

Crates, all from crates.io: `serde_json` (patch files), `zune-png` / `zune-jpeg` / `zune-core` (image decode, PNG encode), `image-webp`, `cc` (build: vendored Syphon core, DeckLink shim), `ab_glyph` + `ttf-parser` (fonts). GL/EGL are loaded with `dlopen` at runtime, no bindings crate.
`player/Cargo.lock` is committed.

## Layout

```
player/                  Cargo workspace; the cables-native binary (players, live switcher, outputs, editor backend)
player/src/main.rs       the commands (render, play, live, mix, …)
player/src/live/         the switcher: MEs, pool, sources, web page
player/crates/cables-core/   cables.gl rebuilt in Rust (library), the part that knows nothing of the switcher:
  src/engine.rs          patch graph: ports, links, value/trigger semantics, frame loop
  src/cgl.rs             CGL port: matrix stacks, shader assembly (as CGL.Shader), meshes, GL state cache
  src/gl.rs              EGL + GLES3 loaded at run time, headless contexts
  src/glm.rs             the gl-matrix functions cables uses, ported 1:1
  src/ops/               op implementations, one per cables objName
  src/mixer.rs           layers + cross-dissolve compositor
  src/anim.rs            keyframe animation (Anim/AnimKey) + patch timer (CABLES.Timer)
  src/fonts.rs           font lookup by family/weight + canvas-like text measure/fill
  src/image.rs           image decoding (zune)
  shaders/               shader sources copied unchanged from cables (MIT)
  src/content.rs         the Content trait (what a live source shows) and a cables patch as content
player/crates/isf/       ISF shaders as content: header, GLSL ES translation, passes, persistent buffers, audio
player/crates/shadertoy/ Shadertoy mainImage code as an ISF document
conformance/lib/         Chrome driver, static server, op bundler, frame protocol, image comparison
conformance/cases/       op cases + stress patches
tutorial/                show-visuals tutorial: README (start here), guide/ (a page per lesson), show/ (the lesson patches), img/
```
