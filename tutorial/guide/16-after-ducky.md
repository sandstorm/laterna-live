# 16 · After Ducky 3D

*Chapter 9 After Ducky 3D · patches `tutorial/show/9-ducky/16a-iris` … `16f-burst` · ME STAGE* —
[all lessons](../README.md)

| 16a Iris | 16b Warp | 16c Contour lines |
|---|---|---|
| ![Fine yellow and coral fibres round a dark pupil](../img/16a-iris.png) | ![Thin streaks of light rushing out of a blue vanishing point](../img/16b-warp.png) | ![Glowing purple and cyan contour lines of a flowing landscape](../img/16c-contours.png) |
| **16d Ring tunnel** | **16e Halftone logo** | **16f Burst on the beat** |
| ![A tunnel of blue, cyan and green ring bands, dark at its far end](../img/16d-ring-tunnel.png) | ![The NeosCon logo as halftone dots, a cyan and a pink print a little apart](../img/16e-halftone-logo.png) | ![Sparks flying out of a bright centre, a streak behind each](../img/16f-burst.png) |

## What it shows

Six looks from the Blender loops of Ducky 3D (YouTube), each redrawn as one 2D fragment shader. Not copies: the
idea of each, at a fraction of the work. 3D renders take seconds a frame; these run live at 50 fps.

- **16a Iris:** thousands of fine fibres round a dark pupil. The pupil narrows when it gets loud.
- **16b Warp:** streaks of light rushing out of a vanishing point. Loud = faster and brighter.
- **16c Contour lines:** glowing contour lines of a slowly flowing landscape, like a living map.
- **16d Ring tunnel:** ring bands in three colours flying towards you, the far end drifting.
- **16e Halftone logo:** the logo as halftone dots, printed twice in cyan and pink a little apart. Loud = further apart.
- **16f Burst on the beat:** on every beat, sparks fly out of the centre and fade; a faint dust between beats.

## The patches

All but 16f have the frame of chapter 8:

```
Sequence ─trigger 0→ AudioAnalyzer (level: Average Volume × gain → Smooth, lesson 06)
Smooth ─Next→ CustomShader_v2 ─trigger→ FullscreenRectangle
              level, CanvasInfo aspect, Timer time → uniforms;  the rest are SEL controls
16e: + Texture_v3 (the logo) → logo, logoAspect
16f: bpm → Interval → random seed + SimpleAnim (1 → 0 in 1.2 s) → env, seed   (the beat of lesson 05)
```

Three tricks carry most of them:

- **Polar coordinates.** `r = length(p)`, `a = atan(p.y, p.x)`. Cut the angle into n thin cells and every cell is a
  fibre (16a), a streak (16b) or a spark (16f), each with its own random number `hash(id)`: its length, brightness,
  speed. Two layers with different n hide the pattern.
- **Depth from the centre.** `z = 0.25 / r` (16d) or `log(r)` (16b): equal steps in depth crowd towards the middle on
  the screen, and the eye reads that as a tunnel or as flight.
- **Lines from a field.** A noise "landscape" h; a contour line is where `h × lines` is close to a whole number (16c).
  `fwidth()` gives the size of one pixel in that number, so the lines stay one pixel thin at any resolution.

16f has no particles on the CPU: the shader knows how long ago the beat was (`env`) and works out where each spark must
be by now. 16e reads the logo per dot at a mipmap level as big as the dot (lesson 14).

## Cost

One pass over the frame each. 16c computes noise 12 times a pixel (three fbm of four layers): still cheap on any GPU,
but the most expensive here. 16e reads the logo twice per pixel.

## Try this

- 16a in the neos colours: inner cyan, outer blue.
- 16b: speed 0 for a still starfield, streaks 400 for a dense one.
- 16c: lines 12 and scale 0.8 for big, calm shapes; speed 0.2 to see it flow.
- 16d: twist 3 turns the tunnel into a spiral.
- 16e: pick the Sandstorm logo in SEL; split 0 gives one clean print in a mix of both colours.
- 16f: bpm to the music; reach 1.2 lets the sparks leave the frame.

## Show notes

- 16b and 16f are loud looks: openers, walk-ins, music. 16a and 16c are calm enough to stay behind a talk.
- Thin lines (16a, 16b, 16c) need a sharp picture. On a coarse LED wall (lesson 10) make them thicker or use fewer.
