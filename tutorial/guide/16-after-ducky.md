# 16 · After Ducky 3D

*Chapter 9 After Ducky 3D · patches `tutorial/show/9-ducky/16a-iris` … `16x-sound-ring` · ME STAGE* —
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

Built from cables ops instead, no code, most of them in real 3D (the `…2-…-ops` patches next to them, and three more):

| 16a2 Iris, 3D | 16c2 Landscape, 3D | 16d2 Ring tunnel, 3D |
|---|---|---|
| ![Thousands of golden fibres around a black pupil, coral further out](../img/16a2-iris-ops.png) | ![A glowing purple wire landscape flown over, a cyan glow on the horizon](../img/16c2-contours-ops.png) | ![Hexagonal rings in blue, cyan and green flying towards the camera into fog](../img/16d2-ring-tunnel-ops.png) |
| **16g2 Logo light rays, ops** | **16i2 Blob, 3D** | **16j2 Organic cells, 3D** |
| ![The NeosCon logo with rays from ZoomBlur](../img/16g2-logo-rays-ops.png) | ![A glossy wobbling blob, blue inside, a lavender rim, a white shine](../img/16i2-blobs-ops.png) | ![A cluster of translucent coral cells with nuclei on dark petrol](../img/16j2-cells-ops.png) |
| **16k Glass cubes, 3D** | **16l Wormhole, 3D** | **16m Logo streaks, 3D** |
| ![Two lattice cubes with glowing glass slabs inside](../img/16k-glass-cubes.png) | ![Light streaks running into a dark hole, copper on the left, blue on the right](../img/16l-wormhole.png) | ![The NeosCon logo in a hyperspace of mint light streaks](../img/16m-logo-streaks.png) |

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

The op versions build a look from cables ops, one step per op, no code to read. Most are real 3D scenes, the way
Ducky 3D works in Blender: RenderToTexture (4x MSAA) → Perspective → meshes with materials → then ImageCompose for
fog, glow, vignette and grain. Link any texture into a VizTexture to see one step alone; change a value and watch.

| Look | Built from |
|---|---|
| 16a2 Iris | Cube_v2 (one thin box, not drawn) → MeshInstancer × 6 rings on CircularPoints (spokes), random lengths and colours per fibre → a black Circle as the pupil (its size follows the level) → glow, ZoomBlur |
| 16c2 Landscape | PerlinNoise texture (moving) → VertexDisplacementMap lifts a 70 × 70 Rectangle → WireframeMaterial (lines + dark fill) → Fog_v4 by depth → glow, horizon band (Gradient) |
| 16d2 Ring tunnel | three Repeat loops (one per colour) of hexagonal Circle_v4 rings, moved by time mod spacing → PhongMaterial + a PointLight → Fog_v4 |
| 16g2 Logo light rays | DrawImage (the logo) → ZoomBlur (smears it towards a point: the rays; two SineAnims move the point) → the sharp logo on top |
| 16i2 Blob | Sphere_v3 → PerlinAreaDeform (3D noise along the normals) → MatCapMaterial with a MatCap built from ops (Gradient + CircleTexture) → glow |
| 16j2 Organic cells | MeshInstancer of spheres at random points (membranes) and smaller ones inside (nuclei) → MatCap → wobble, fog, glow |
| 16k Glass cubes | Repeat loops of thin Cube_v2 bars (the lattice) and slabs with a frame texture as colour and opacity → Fog_v4, glow |
| 16l Wormhole | 200 thin Circle_v4 rings along a bent path (MathExpression), shrinking with depth; each shows one row of a sparse noise texture (Noise → Levels), so bright grains line up into streaks → Fog_v4 → ZoomBlur, Levels, Gradient (copper → blue) |
| 16m Logo streaks | the logo on a Rectangle in 3D, MeshInstancer of long thin boxes at random points flying towards the camera → Fog_v4 → glow |

In the switcher (SEL) the op versions have controls like their shader twins, under the same names where they mean the
same: `rings`, `twist`, `speed`, `colA` … Each is a patch variable linked to the ops' ports. Its range is in the
title of its VarSetNumber op (`rings  range 4 40`); a colour is three variables `colA R`, `colA G`, `colA B`,
one colour picker in SEL.

Three things learned building them:

- **cables' camera sits at 0, 0, 2** looking down -Z: place objects behind z = 2.
- **Point lights don't get darker with distance** in PhongMaterial_v7 (it measures the distance after normalizing it:
  always 1). For depth use Fog_v4 with the RenderToTexture's `textureDepth`.
- **PerlinAreaDeform with Calc Normals needs tangents**, which MatCapMaterial_v3 only reads with a normal map: give it
  a flat one (one colour, 0.5 0.5 1, intensity 0), or the shader fails.

Cost: a few hundred to a few thousand instances and six to twelve image passes at 1080p are easy for a GPU; the
blurs run at quarter size (lesson 09). Repeat loops (16d2, 16l) cost CPU per ring and frame: fine for 200, use
MeshInstancer for thousands (lesson 13). Check the switcher's cost number if a machine is weak.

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

## Audio looks (16n to 16x)

Eleven more looks after Blender loops (reference stills the owner collected), each one CustomShader that listens to the sound. Shaders, not ops: built from ops they looked clearly weaker. They are written to be read: open Fragment Code, every function says what it does and which control or sound drives it.

| 16n Ripple text | 16o Halftone glow | 16p Light torus |
|---|---|---|
| ![The NeosCon logo pushed through rings, torn into dark slivers on pale lilac paper with a magenta glow](../img/16n-ripple-mark.png) | ![A huge letter a as a grid of dots, white in the stroke, mint at its edges, glowing](../img/16o-halftone-glow.png) | ![A tilted torus made of thin cyan and mint light lines, a funnel of rings through its hole](../img/16p-light-torus.png) |
| **16q Light particles** | **16r LED dot matrix** | **16s Glass cables** |
| ![The logo made of golden particles, god rays from a light behind it, sparks flying out](../img/16q-light-particles.png) | ![Amber LED dots forming the logo, beams of light streaks shooting out of a cluster](../img/16r-light-dots.png) | ![Glass tubes lit electric blue swirling through a navy room](../img/16s-glass-cables.png) |
| **16t Glass spheres** | **16u Fluted glass** | **16v Light lines** |
| ![Polished copper, rose and orange spheres in a hexagonal grid](../img/16t-glass-spheres.png) | ![Reeded glass ribs in front of blurred blue, teal and mint colour](../img/16u-fluted-glass.png) | ![Green, blue, yellow and red light lines pinching into a bright band, an hourglass from the side](../img/16v-light-lines.png) |
| **16w Tile shatter** | **16x Sound ring** |  |
| ![An eye with the logo on it, cut into tiles of many sizes](../img/16w-tile-shatter.png) | ![Thin violet lines in a ring on a dark floor, lifted into peaks by the sound](../img/16x-sound-ring.png) |  |

### The frame they share

```
Sequence ─trigger 0→ AudioAnalyzer ─→ level (Average Volume × gain → Smooth, lesson 06)
                                    ─→ bass (FFT[2] / 255 → Smooth: fast up, ~0.3 s down)
                                    ─→ beat (bass > its average + threshold → SimpleAnim 0→1 in 0.5 s → OneMinus, lesson 07)
                                    ─→ fft (ArrayToTexture: the spectrum as a texture, lesson 08)
         ─trigger 1→ TextTexture_v6 (the text variable; FontFile loads the font)      16n, 16o, 16q, 16r, 16w only
         ─trigger 2→ CustomShader_v2 → FullscreenRectangle
                     time, aspect, level, bass, beat, fft (+ logo, textTex) → uniforms; the rest are SEL controls
```

The looks with letters (16n, 16o, 16q, 16r, 16w) get the logo **and** a text; the switch `useText` in SEL picks one,
the logo is an image control, `text` a text control. Bold short words tear, glitter and light up best; thin logo
lettering (the "CONFERENCE" of NeosCon) is near the limit of the dots and tiles. `gain` and `threshold` (SEL) set how
strongly the sound counts and how easily a beat fires: set them at the sound check. The shaders and their descriptions
live in `tools/tutorial-looks/` (one file per idea; `look.ts` has what they share), the frame in
`tools/tutorial-show.ts` (`audioLook`).

Beat envelope, learned on the way: SimpleAnim_v2 reads start and end only when its duration changes or on a reset, so
`start 1, end 0` with the default duration runs 0 → 1 until the first beat. The frame runs it 0 → 1 and takes 1 − x.

### 16n Ripple text

- **16n Ripple text:** the logo (or a word) pushed through rings that spread from a slowly wandering point, cut hard so the strokes tear into strips and slivers along the rings. Dark ink on pale lilac paper with a magenta glow at the edges; `dark` switches to light on black. Loud = more torn; every beat sends a strong wave out from the centre.

The rings are a sawtooth of the distance to a centre point (not a sine). Every ring reads the mark from a slightly different place (the pixel moved by the sawtooth), so a stroke is cut into strips that no longer line up: the comb. Across each ring the shader lowers the mark's value a little more, so each strip tapers to a point. Then a hard cut at 0.5 (`fwidth` keeps the edge smooth). The magenta glow is the same field read through a blurrier mipmap level of the mark: it bleeds out of the torn edges, not out of clean letters. In the Blender loop this was Wave Texture -> displace -> Less Than; here it is one function, `field()`.

Try: `dark` on for the night version; `tear` 0 for clean letters with only the rings; `rings` 40 for big, slow tears. A bold word tears best: useText on.

Cost: three reads of the mark and two noises a pixel: cheap.

### 16o Halftone glow

- **16o Halftone glow:** one huge letter (or the logo) as a dense grid of round dots, big and white in the stroke, shrinking and turning mint towards its edges, tiny violet dots in the dark around it, all glowing. Loud = the stroke swells; the bass makes the dots pulse; a beat sends a ring of bigger dots outwards.

As in 16e, each dot reads the mark once per cell at a mipmap level a few cells wide. 16o reads it twice: a little blurred for the dot's size, more blurred for its colour. That second value is a "distance to the edge" (high deep in the stroke, middle at its edge, zero outside); a gradient map turns it into white / mint / violet. The blur must reach outside the mark's rectangle, so `cover()` holds the position at the border and fades it with the distance, instead of markCover()'s hard 0.

Try: the text "a" in SEL; `blur` 4 for a soft, wide mint edge; `rows` 40 for big dots.

Cost: eight reads of the mark a pixel (two per cell, four for the bloom), no loops: cheap.

### 16p Light torus

- **16p Light torus:** a big donut made only of thin lines of light (the long way and the short way round), turning slowly, a funnel of rings spiralling down through its hole. `shape` turns it into a sphere, a tube or a spiral vortex (in between they morph). Loud = faster, brighter highlights; the kick swells the shape, each beat sends a band of light once round it.

The shape is not a solid but a see-through shell: each ray walks through it (sphere tracing on the unsigned distance), and every time it crosses the shell (front, back, the funnel) the shader asks whether that point lies on a line and adds its light, far crossings dimmer. All four shapes are round about one axis, so the same two angles describe a point on any of them; lines are where one angle x the line count is a whole number, and a sawtooth along each line gives the travelling highlights.

Try: `shape` 2.5 (the tube half into the vortex); `funnel` 0 and `lines` 96 for a pure, dense light wireframe.

Cost: up to 80 ray steps a pixel, each a few distance functions: the heaviest of the new looks, but simple steps.

### 16q Light particles

- **16q Light particles:** the logo (or a text) made of thousands of small golden particles, each twinkling on its own; a warm light behind the letters throws god rays that stream out between them, sparks fly out of the light. On a beat the particles burst out of the letters and fall back; loud = a brighter light, longer rays; the bass makes the particles shimmer.

There is no particle list. The frame is cut into a grid of cells; every cell holds one particle at a random spot of its own (a hash of the cell). The particle reads the mark at a mipmap level as big as its cell (so thin strokes get particles too) and shows only where the mark is; coverage becomes a probability, so the edges fray. On a beat each of the three layers is drawn a little bigger around the centre, the near ones most: the particles fly out at different speeds. The god rays are noise read on a circle around the light (thin bright shafts that wrap round without a seam); each pixel walks 24 steps back to the light and adds up the letters it passes: their shadow.

Try: `useText` on and a short bold word: big letters show the particles best.

Cost: about 33 texture reads a pixel (24 for the shadows) plus three particle layers: fine at 1080p50.

### 16r LED dot matrix

- **16r LED dot matrix:** a wall of round amber LEDs. The logo lights up in blocky pixels, blocks of light wander beside it, the spectrum rises as an equaliser in the dim dots. On every beat, beams of thin light streaks shoot out of a few clusters of dots, from new places each beat; in silence a slow beam comes and goes.

Each pixel looks only at its own LED and works out how lit it is: the mark read at the dot's size (blocky pixel letters), noise on a coarse grid of 4 x 3 blocks (the wandering blocks), `spectrum()` per pair of columns (the equaliser), and the clusters that fire. The shader gets no beat counter, but it can work one out: `beat` falls from 1 to 0 in 0.5 s, so the last beat was at `time - (1 - beat) x 0.5`; rounded and hashed, that number stays the same for a whole beat and is new on the next one. A beam is noise read on a circle around the cluster, raised to a high power so only thin streaks remain; they fan out away from the frame's centre, as if the light came towards the camera.

Try: `blocks` 0 and `rows` about 30 for a clean, coarse matrix sign.

Cost: 2 texture reads and up to 5 beams (about 6 noise reads each) a pixel: cheap.

### 16s Glass cables

- **16s Glass cables:** glass tubes swirl and cross through a navy room in long waves, some lit electric blue from inside. Beats send pulses of light along them, the level brightens their light, the bass makes the waves swing wider.

Every cable is a wave (two sines of x, each in its own turned coordinates, so they cross). The distance from a pixel to the wave's centre line, divided by the radius, is a place on the tube's round cross-section (s from -1 to 1); from s comes a normal. With the normal, glass is easy: look at the background a little off (refraction), darken the rims where the glass is seen edge-on, add a sharp highlight from a light above. Cables are drawn far to near, each over the ones before: depth without a depth buffer. Far cables are thinner, darker and softer.

Try: `cables` 24 and `thick` 0.6 for a fine web; `glow` 0 for clear glass only.

Cost: a loop over up to 24 cables a pixel; only pixels inside a tube read the background a second time.

### 16t Glass spheres

- **16t Glass spheres:** polished balls in copper, rose, orange and red-brown, packed in a hexagonal grid, each mirroring a soft studio window. The bass makes them swell (each by the spectrum band of its column), a beat swings the light, loud = warmer colours.

Two shifted square grids make a hexagonal one; the nearest grid point is a ball's centre. Inside a ball, z = sqrt(1 - x² - y²) gives the normal. The shader mirrors the view on it (`reflect`) and `env()` returns what the mirror sees: a soft gradient, an oval softbox, a small hard light opposite, at the horizon the colours of the six neighbours. Fresnel makes the rims mirror more and whiter; the ball's colour tints the reflection on its face: polished coloured glass or metal.

Try: `size` 0.2 for many small balls; all four colours blue and grey for chrome.

Cost: seven grid lookups a pixel: very cheap.

### 16u Fluted glass

- **16u Fluted glass:** a panel of reeded glass in front of soft drifting colour; every rib shows its own squeezed slice of what lies behind. Each blob follows a band of the spectrum, the bass bends the ribs harder, a beat sends a soft wave across them.

`fract(x × ribs)` gives the rib and the place across it (f). Each rib is a little lens: it looks up the background at its own centre plus a slice about a third of the frame wide, squeezed, turned round and pushed further at the steep edges; red, green and blue bend by slightly different amounts. Then the shading: light from the left, a bright edge line, a dark seam.

Try: `ribs` 15 and `bend` 2 for big lenses; a coral and sand palette for warm glass.

Cost: the seven-blob background four times a pixel: cheap.

### 16v Light lines

- **16v Light lines:** countless thin lines of light stream in from the left and right and pinch into one bright band through the middle, an hourglass seen from the side, mostly green with cyan, blue, yellow and orange-red. Loud = faster and brighter; the kick squeezes the pinch and the beat flashes the middle band.

No line is drawn one by one. Every line follows y = number / lines x halfWidth(x), with halfWidth small in the middle and large at the edges; turned round, the pixel's height says which line number would pass through it, and the nearest whole numbers are the nearest lines. In the middle the lines come closer than a pixel and melt into the bright band by themselves. Four layers with different bends and counts cross and hide the pattern; each line listens to its own band of the spectrum (middle lines low, outer lines high), which pushes it out and brightens it.

Try: `pinch` 0.005 and `spread` 1.4 for a razor-thin, wide-open bow tie; colA in the neos cyan.

Cost: 4 layers x 3 nearby lines a pixel, no loop over the lines: cheap.

### 16w Tile shatter

- **16w Tile shatter:** an eye close up with the logo (or a text) on it, cut into tiles: big ones, small ones, flat strips. Every half minute the tiles break away, fly past you, float scattered in the dark and come back together. Loud = it breaks further; every beat cracks it.

3D tiles, faked in 2D. Every tile belongs to one of eight groups, each group at one depth `d`; in perspective a pixel `p` shows what lies at `p x d` on that group's plane. So for each group the shader looks up the tile there (`tileAt`: a grid subdivided by chance), checks that the tile belongs to the group and the pixel lies inside it, and paints the hits far to near. While the picture is whole every `d` is about 1 and each pixel finds exactly one tile; when it breaks, each group flies along its own `d` (near ones grow and spread out from the centre, far ones shrink into it), tiles shrink, vanish one by one and get cyan rims. The picture is drawn from noise (`eye()`), the mark on top.

Try: `shatter` 1 keeps it broken even in silence (0.1: nearly whole); `tiles` 18 for a fine mosaic; useText on for a word on the eye.

Cost: eight tile lookups a pixel; the picture (a few noises) once per tile hit, usually one or two.

### 16x Sound ring

- **16x Sound ring:** thirty thin violet lines in a ring on a dark floor, seen from above at an angle; the sound lifts them into peaks all round, like a spectrum bent into a circle; a beat runs out through the rings as a ripple.

The whole 3D is one formula: a floor point at angle `th` on a ring of radius `R` lands at `x = R cos(th) F / w`, `y = (R sin(th) TILT + h) F / w`, `w` its distance. For each ring the shader finds the two angles (front and back) whose `x` is this pixel's `x` (three fixed-point steps), asks `ringHeight()` how high the ring stands there, and draws a thin line by the distance to that height. The spectrum goes round mirrored (no seam); each ring is turned a little further and a noise running outwards scales the peaks, so the outer lines look like older spectra.

Try: `rings` 40 and `glow` 2 for a dense, hazy ring; `spin` 0 holds the spectrum still; colB cyan for the neos colours.

Cost: rings x 2 arcs a pixel, a few multiplications each; arcs that cannot reach the pixel are skipped early, only the near ones read the spectrum: the second heaviest after 16p, check its cost number on the show machine.

## Show notes

- 16b, 16f and 16g are loud looks: openers, walk-ins, music. 16a, 16c, 16i and 16j are calm enough to stay behind a
  talk.
- Thin lines (16a, 16b, 16c) need a sharp picture. On a coarse LED wall (lesson 10) make them thicker or use fewer.
