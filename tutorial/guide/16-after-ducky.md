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

Ten more looks after Blender loops (reference stills the owner collected), each one CustomShader that listens to the sound. Shaders, not ops: built from ops they looked clearly weaker. They are written to be read: open Fragment Code, every function says what it does and which control or sound drives it.

| 16n Ripple text | 16o Halftone glow | 16p Light torus |
|---|---|---|
| ![The NeosCon logo pushed through rings, torn into dark slivers on pale lilac paper with a magenta glow](../img/16n-ripple-mark.png) | ![A huge letter a as a grid of dots, white in the stroke, mint at its edges, glowing](../img/16o-halftone-glow.png) | ![A tilted torus made of thin cyan and mint light lines, a funnel of rings through its hole](../img/16p-light-torus.png) |
| **16q Light particles** | **16r LED dot matrix** | **16s Glass cables** |
| ![The logo made of golden particles, god rays from a light behind it, sparks flying out](../img/16q-light-particles.png) | ![Amber LED dots forming the logo, beams of light streaks shooting out of a cluster](../img/16r-light-dots.png) | ![Clear glass tubes swirling in front of soft violet, mint and coral light, bending it](../img/16s-glass-cables.png) |
| **16u Fluted glass** | **16v Light lines** | **16w Photo logo** |
| ![Reeded glass ribs in front of blurred blue, teal and mint colour](../img/16u-fluted-glass.png) | ![Green light lines pinching into bright waists, one after another into the distance](../img/16v-light-lines.png) | ![Small photo tiles forming the word NEOS as a mosaic](../img/16w-photo-logo.png) |
| **16x Sound ring** |  |  |
| ![Thin violet lines in a ring on a dark floor, lifted into peaks by the sound](../img/16x-sound-ring.png) |  |  |

### The frame they share

```
Sequence ─trigger 0→ AudioAnalyzer ─→ level (Average Volume × gain → Smooth, lesson 06) → energy (Smooth: ~3 s up, ~8 s down)
                                    ─→ bass (FFT[2] / 255 → Smooth: fast up, ~0.3 s down)
                                    ─→ beat (bass > its average + threshold → SimpleAnim 0→1 in 0.5 s → OneMinus, lesson 07)
                                    ─→ fft (ArrayToTexture: the spectrum as a texture, lesson 08)
         ─trigger 1→ TextTexture_v6 (the text variable; FontFile loads the font)      16n, 16o, 16q, 16r, 16w only
         ─trigger 2→ CustomShader_v2 → FullscreenRectangle
                     time, aspect, level, energy, bass, beat, fft (+ logo, textTex, photos) → uniforms; the rest are SEL controls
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

- **16p Light torus:** a big donut made only of thin lines of light (the long way and the short way round), turning slowly, a funnel of rings spiralling down through its hole. `shape` turns it into a sphere (1), a tube (2), a spiral vortex (3), a trefoil knot (4), two linked rings (5) or a waving sheet (6); in between they flow into each other. `fly` takes the camera from the outside view onto a roller-coaster ride through the hole, off the axis, close to the tube. Loud = brighter lines with longer highlights; the kick swells the shape (and lifts the sheet), each beat sends a band of light along every line.

The shape is not a solid but a see-through shell: each ray walks through it (sphere tracing on the unsigned distance), and every time it crosses the shell (front, back, the funnel) the shader asks whether that point lies on a line and adds its light, far crossings dimmer. Every shape gets two surface coordinates (round the axis and round the tube, along the knot and round it, x and z on the sheet); lines are where a coordinate x the line count is a whole number, and a sawtooth along each line gives the travelling highlights. The knot is cheap: a trefoil winds round a ring, so in each half plane through the axis it passes through just two spots, and the distance to the nearer one is the distance to its tube. The flight is a coil round the torus' tube, a closed loop, so it never jumps; lines close to the lens are drawn thinner so they streak past as threads. The funnel has its own controls: `funnelDepth`, `funnelWidth`, `funnelRings`, `funnelSpeed` (negative: the rings flow up); it fades out while flying and on the rings and the sheet, which would cross it.

Try: `fly` 1 with `speed` 1.5 (the ride); `fly` 0.5 (a close-up of the ring); `shape` 5 (the linked rings); `funnelDepth` 2.8, `funnelRings` 30, `funnelSpeed` -1 (a long funnel flowing up); `funnel` 0 and `lines` 96 for a pure, dense light wireframe. Animate `shape` slowly from 0 to 6: the shell bends from one form into the next (the two distances are mixed), while the old lines fade out and the new ones fade in on it.

Cost: up to 80 ray steps a pixel, each one distance function (the knot: two short lengths), plus the funnel while it shows; two shapes only while `shape` is between two whole numbers. The heaviest of the new looks: check its cost number on the show machine. Moving `speed` while flying makes the camera jump along its path (the flight is time × speed).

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

- **16s Glass cables:** thick, clear glass tubes swirl through a dark room full of soft coloured light. You see the room through every tube, magnified, flipped and split into colour fringes, with bright rims and a sharp white highlight. The light blobs follow the spectrum and glow with the level, the bass swells the tubes, a beat sends a soft glint along every second tube.

Glass is invisible by itself: you only see what it does to what lies behind it. So the look first paints something worth bending: six soft colour blobs and small bokeh dots (`backdrop()`). Each tube is a wave of two sines at its own angle; the distance from a pixel to its centre line says where the pixel lies on the round cross-section. A glass rod is a cylinder lens: it shows the world behind it magnified and flipped, so inside the tube `backdrop()` is read on the other side of the centre line, further out, stretched hard near the rims; red and blue bend a little differently (the fringes). Then the surface: Fresnel (the rims mirror the room, the face stays clear), a dark line just inside the rim, a white highlight, a thin back light and a caustic band. Tubes are drawn far to near, and `backTubes()` draws the tubes behind each one, bent the same way.

Try: `bend` from 0 to 2: from a thin outline to a heavy lens; `cables` 3 and `thick` 2 for a few fat glass rods.

Cost: up to 12 tube distances a pixel and one backdrop of six blobs; inside a tube two more backdrops and the tubes behind it: about 1.7 × 16u.

### 16u Fluted glass

- **16u Fluted glass:** a panel of reeded glass in front of soft drifting colour; every rib shows its own squeezed slice of what lies behind. Each blob follows a band of the spectrum, the bass bends the ribs harder, a beat sends a soft wave across them.

`fract(x × ribs)` gives the rib and the place across it (f). Each rib is a little lens: it looks up the background at its own centre plus a slice about a third of the frame wide, squeezed, turned round and pushed further at the steep edges; red, green and blue bend by slightly different amounts. Then the shading: light from the left, a bright edge line, a dark seam.

Try: `ribs` 15 and `bend` 2 for big lenses; a coral and sand palette for warm glass.

Cost: the seven-blob background four times a pixel: cheap.

### 16v Light lines

- **16v Light lines:** thin lines of light pinch into bright waists, hourglass after hourglass, mostly green with cyan, blue, yellow and orange-red, and the camera flies along them: near lines stream past, far waists come out of the distance. The music builds it up: a loud passage grows lines out of the waists one after another, brings in more layers and makes everything wider, faster and brighter; a quiet passage lets it sink back to a few calm lines. The kick squeezes the waists, every beat sends a pulse out along the lines and shoots a new line out.

No line is drawn one by one. Every line follows y = number / lines x halfWidth(x), with halfWidth small at a waist and large between two (a sin² curve, so it repeats forever); turned round, a point's height says which line number would pass through it, and the nearest whole numbers are the nearest lines. The lines lie on four planes at different depths: each pixel's camera ray hits each plane, and the hit point is tested, so perspective and parallax cost a division. A shader remembers nothing between frames, so the build-up comes from `energy`: the level smoothed over seconds by the frame (up in ~3 s, down in ~8 s). Every line has a random threshold; once the energy passes it, the line grows from its waist outwards. Where lines come closer than about two pixels they melt into a soft sheen: each waist becomes one bright band.

Try: `angle` 0 and `speed` 1.5 for the side view with hourglasses streaming past; `build` 0.6 for a full picture even when the music is quiet.

Cost: up to 4 planes x 3 nearby lines a pixel, no loop over the lines: cheap.

### 16w Photo logo

- **16w Photo logo:** many photos as small square tiles swarm through the dark, turning, tilting and flying past you. About every 24 seconds they land as a photo mosaic in the shape of the word (or logo), hold it, then burst apart again; the other tiles keep flying behind it, dimmed. Loud = a wilder flight and tiles that jitter out of place; every beat makes tiles flip round and pulls the swarm towards you.

3D tiles, faked in 2D. The plane is a grid of tiles, each showing a crop of one of 16 photos. Every tile belongs to one of six groups, and a group sits at one depth `d`: a pixel `p` sees the point `p × d` on that group's plane, so each group costs one grid lookup a pixel, never a loop over all tiles. A tile whose home cell lies on the mark (`onMark`: the mark's cover read from a mipmap level) is a mark tile; to assemble, the mark tiles' depth goes to 1 and their drift to 0, so they land on their home cells. Inside its cell a tile is shrunk, shifted, turned and tilted (it narrows, the back shows). Near tiles get soft edges, far ones sink into the dark: a cheap depth of field.

The photos are one image, `photos` (an image control in SEL): 4 × 4 photos, numbered left to right, top to bottom. The placeholder (`tools/tutorial-looks/assets/photos-placeholder.jpg`) is coloured plasma; build one from 16 event photos with `magick montage 01.jpg … 16.jpg -tile 4x4 -geometry 512x512+0+0 photos.jpg` and pick it in SEL (or replace the file). Faces and contrast read much better than the plasma, which turns into confetti at this tile size.

Try: `tiles` 32 for a finer mosaic; `chaos` 1 for a storm even in silence; `rest` 0 so only the mark stands. The default is the text NEOS (`useText` on): of the thin NeosCon logo only the big N becomes a mosaic.

Cost: twelve cell lookups a pixel (a few hashes and one mipmap read each), one photo read per tile hit, usually one or two.

### 16x Sound ring

- **16x Sound ring:** thirty thin violet lines in a ring on a dark floor, seen from above at an angle; the sound lifts them into peaks all round, like a spectrum bent into a circle; a beat runs out through the rings as a ripple.

The whole 3D is one formula: a floor point at angle `th` on a ring of radius `R` lands at `x = R cos(th) F / w`, `y = (R sin(th) TILT + h) F / w`, `w` its distance. For each ring the shader finds the two angles (front and back) whose `x` is this pixel's `x` (three fixed-point steps), asks `ringHeight()` how high the ring stands there, and draws a thin line by the distance to that height. The spectrum goes round mirrored (no seam); each ring is turned a little further and a noise running outwards scales the peaks, so the outer lines look like older spectra.

Try: `rings` 40 and `glow` 2 for a dense, hazy ring; `spin` 0 holds the spectrum still; colB cyan for the neos colours.

Cost: rings x 2 arcs a pixel, a few multiplications each; arcs that cannot reach the pixel are skipped early, only the near ones read the spectrum: the second heaviest after 16p, check its cost number on the show machine.

## Show notes

- 16b, 16f and 16g are loud looks: openers, walk-ins, music. 16a, 16c, 16i and 16j are calm enough to stay behind a
  talk.
- Thin lines (16a, 16b, 16c) need a sharp picture. On a coarse LED wall (lesson 10) make them thicker or use fewer.
