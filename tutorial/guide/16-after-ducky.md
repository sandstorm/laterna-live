# 16 · After Ducky 3D

*Chapter 9 After Ducky 3D · patches `tutorial/show/9-ducky/16a-iris` … `16j-cells` · ME STAGE* —
[all lessons](../README.md)

| 16a Iris | 16b Warp | 16c Contour lines |
|---|---|---|
| ![Fine yellow and coral fibres round a dark pupil](../img/16a-iris.png) | ![Thin streaks of light rushing out of a blue vanishing point](../img/16b-warp.png) | ![Glowing purple and cyan contour lines of a flowing landscape](../img/16c-contours.png) |
| **16d Ring tunnel** | **16e Halftone logo** | **16f Burst on the beat** |
| ![A tunnel of blue, cyan and green ring bands, dark at its far end](../img/16d-ring-tunnel.png) | ![The NeosCon logo as halftone dots, a cyan and a pink print a little apart](../img/16e-halftone-logo.png) | ![Sparks flying out of a bright centre, a streak behind each](../img/16f-burst.png) |
| **16g Logo light rays** | **16h Logo from embers** | **16i Glass blobs** |
| ![The NeosCon logo glowing, shafts of cyan and purple light streaming out of its letters](../img/16g-logo-rays.png) | ![Rising embers flaring up along the outline of the Sandstorm logo](../img/16h-logo-embers.png) | ![Glass blobs melting into each other, the grid behind them bent through the glass](../img/16i-blobs.png) |
| **16j Organic cells** | | |
| ![Glowing coral cell walls with sand-coloured nuclei on dark petrol](../img/16j-cells.png) | | |

Six of them also come built from cables ops, no code (the `…2-…-ops` patches next to them):

| 16a2 Iris, ops | 16c2 Contour lines, ops | 16d2 Ring tunnel, ops |
|---|---|---|
| ![Yellow rays round a black pupil, from stripes bent by PolarCoords](../img/16a2-iris-ops.png) | ![Purple contour lines with a glow, from noise, Posterize and EdgeDetection](../img/16c2-contours-ops.png) | ![Blue and cyan rings around a dark centre, from circular stripes and Twirl](../img/16d2-ring-tunnel-ops.png) |
| **16g2 Logo light rays, ops** | **16i2 Blobs, ops** | **16j2 Organic cells, ops** |
| ![The NeosCon logo with rays from ZoomBlur](../img/16g2-logo-rays-ops.png) | ![Blue blobs melting into each other with a cyan rim, from circles, Blur and Levels](../img/16i2-blobs-ops.png) | ![Coral cell walls from Voronoise and EdgeDetection](../img/16j2-cells-ops.png) |

## What it shows

Ten looks after the Blender loops of Ducky 3D (YouTube), each redrawn as one 2D fragment shader. Not copies: the
idea of each, at a fraction of the work. 3D renders take seconds a frame; these run live at 50 fps.

- **16a Iris:** thousands of fine fibres round a dark pupil. The pupil narrows when it gets loud.
- **16b Warp:** streaks of light rushing out of a vanishing point. Loud = faster and brighter.
- **16c Contour lines:** glowing contour lines of a slowly flowing landscape, like a living map. Here and
  there a short piece of line flares up and fades (`sparkle`, 0 = off).
- **16d Ring tunnel:** ring bands in three colours flying towards you, the far end drifting.
- **16e Halftone logo:** the logo as halftone dots, printed twice in cyan and pink a little apart. Loud = further apart.
- **16f Burst on the beat:** on every beat, sparks fly out of the centre and fade; a faint dust between beats.
- **16g Logo light rays:** the logo glows and shafts of light stream out of its letters; the light source wanders.
- **16h Logo from embers:** embers rise through the dark and flare up where they cross the logo's outline.
- **16i Glass blobs:** blobs of glass drifting and melting into each other; the grid behind bends through them, its colours split a little at the rims.
- **16j Organic cells:** glowing cell walls with a nucleus in each, a second layer of bigger cells far behind.

## The shader patches

All shader versions but 16f have the frame of chapter 8:

```
Sequence ─trigger 0→ AudioAnalyzer (level: Average Volume × gain → Smooth, lesson 06)
Smooth ─Next→ CustomShader_v2 ─trigger→ FullscreenRectangle
              level, CanvasInfo aspect, Timer time → uniforms;  the rest are SEL controls
16e, 16g, 16h: + Texture_v3 (the logo) → logo, logoAspect
16f: bpm → Interval → random seed + SimpleAnim (1 → 0 in 1.2 s) → env, seed   (the beat of lesson 05)
```

## Shader or ops?

Each op version builds the same idea from cables ops, one step per op: ImageCompose, then layers and effects below it.
Link any `texture_out` into a VizTexture to see one step alone; change a value and watch. No code to read.

In the switcher (SEL) the op versions have the controls of their shader twins, under the same names: `rings`,
`twist`, `speed`, `colA` … Each is a patch variable linked to the ops' ports. Its range is in the title of its
VarSetNumber op (`rings  range 4 40`); a colour is three variables `colA R`, `colA G`, `colA B`, one colour
picker in SEL. Not every control has a twin: the blobs' count and speed would need an op per blob, the iris and
contour lines have no sparkle.

| Look | Built from |
|---|---|
| 16a2 Iris | Stripes (160 thin lines) × PerlinNoise → PolarCoords (lines become rays) → ZoomBlur → radial Gradient (colour, fade) → CircleTexture (the pupil; Size from the level) |
| 16c2 Contour lines | PerlinNoise → Posterize (12 steps) → EdgeDetection (the steps' borders) → RgbMath (colour) → glow (Blur at quarter size, add) |
| 16d2 Ring tunnel | radial Gradient → Stripes (circular, black, Offset moving) → Twirl (spiral) → CircleTexture (dark far end) |
| 16g2 Logo light rays | DrawImage (the logo) → ZoomBlur (smears it towards a point: the rays; two SineAnims move the point) → the sharp logo on top |
| 16i2 Blobs | five soft CircleTextures (add), each moved by two SineAnims → Blur → Levels (a hard cut: close circles melt) → colour, EdgeDetection rim, ChromaticAberration, glow |
| 16j2 Organic cells | Voronoise (cells in random greys) → EdgeDetection (the walls) → Levels → RgbMath → Voronoise centres (nuclei) → Wobble |

What the ops can't do: anything per pixel that depends on a computed shape (the glass in 16i, sparkles on the lines in
16c, depth that crowds the rings towards the middle in 16d, a ring of fibres that grows from the pupil). The op
versions are a little coarser, and PolarCoords ignores the frame's aspect, so the iris is an oval.

Cost: every op is one pass over its texture. Six to twelve passes at 1080p are nothing for a GPU; the blurs run at
quarter size (lesson 09). The shader versions are one pass each. Either is fine for a show; check the switcher's cost
number (lesson 13) if a machine is weak.

The particle looks (16f burst, 16h embers) and the halftone logo (16e) stay shaders: there are no native particle ops.

## How the shaders work

Three tricks carry most of them:

- **Polar coordinates.** `r = length(p)`, `a = atan(p.y, p.x)`. Cut the angle into n thin cells and every cell is a
  fibre (16a), a streak (16b) or a spark (16f), each with its own random number `hash(id)`: its length, brightness,
  speed. Two layers with different n hide the pattern.
- **Depth from the centre.** `z = 0.25 / r` (16d) or `log(r)` (16b): equal steps in depth crowd towards the middle on
  the screen, and the eye reads that as a tunnel or as flight.
- **Lines from a field.** A noise "landscape" h; a contour line is where `h × lines` is close to a whole number (16c).
  `fwidth()` gives the size of one pixel in that number, so the lines stay one pixel thin at any resolution.

16f has no particles on the CPU: the shader knows how long ago the beat was (`env`) and works out where each spark must
be by now. 16h does the same with embers: every cell of a grid that moves up holds one ember, and the ember asks the
logo (blurred: a coarse mipmap level) whether it sits on the outline. 16e reads the logo per dot at a mipmap level as
big as the dot (lesson 14).

**Light rays (16g)** are the 2D version of volumetric light: each pixel takes 48 steps towards the light source and adds
up the logo's light it passes, each step a little weaker. Pixels behind a letter (seen from the source) collect a lot:
a shaft of light.

**Organic shapes** come from distances that melt and bend:

- **16i:** the distance to each blob is `length(p − centre) − radius`; `smin` (a smooth minimum) melts them where they
  come close. The slope of that distance is the direction of the surface; pretending the blob is round in depth turns
  it into a normal. The normal bends what lies behind (refraction: sample the background a little off, each colour by a
  slightly different amount, and the rims get rainbow edges), plus a highlight and a shimmer at the rims.
- **16j:** Voronoi cells: every grid cell holds one moving point, a pixel belongs to the nearest one, and the walls lie
  where two points are equally near (`F2 − F1` is small). Noise bends the grid first, so the walls curve.

## Cost

One pass over the frame each. 16g reads the logo 50 times a pixel and 16i measures its blobs five times (for the
slope): both still cheap on any GPU, but the most expensive here with 16c (noise 12 times a pixel). 16e reads the logo
twice per pixel.

## Try this

- 16a in the neos colours: inner cyan, outer blue.
- 16b: speed 0 for a still starfield, streaks 400 for a dense one.
- 16c: lines 12 and scale 0.8 for big, calm shapes; speed 0.2 to see it flow; sparkle 0 for clean lines.
- 16d: twist 3 turns the tunnel into a spiral.
- 16e: pick the Sandstorm logo in SEL; split 0 gives one clean print in a mix of both colours.
- 16f: bpm to the music; reach 1.2 lets the sparks leave the frame.
- 16g: rays 1.5 for shafts across the whole frame; the Sandstorm logo in sand and coral.
- 16h: rise 0 and the embers hang still: the outline stays, made of dots.
- 16i: soft 0.4 melts everything into one blob; blobs 3 for a calm picture.
- 16j: cells 12 for fine tissue; speed 0 freezes it.

## Show notes

- 16b, 16f and 16g are loud looks: openers, walk-ins, music. 16a, 16c, 16i and 16j are calm enough to stay behind a
  talk.
- Thin lines (16a, 16b, 16c) need a sharp picture. On a coarse LED wall (lesson 10) make them thicker or use fewer.
