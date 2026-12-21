# Brand looks

*Showcase, group Brand · patches `shows/showcase/brand/15a-neos-mosaic` … `15e-tile-floor` · ME STAGE* —
[the showcase](../README.md) · lessons named here are the [tutorial](../../../tutorial/README.md)'s

| 15a neos.io mosaic | 15b sandstorm.de hits |
|---|---|
| ![Navy and blue square tiles, each a slightly different shade](../img/15a-neos-mosaic.png) | ![A coral and petrol rounded diamond over a pattern of small sand diamonds](../img/15b-sandstorm-hits.png) |
| **15d Glowing columns** | **15e Tile floor** |
| ![Columns of soft amber dots, dark blobs drifting through them](../img/15d-glow-columns.png) | ![A floor of rounded navy tiles at an angle, cyan light where a point wanders](../img/15e-tile-floor.png) |

## What it shows

Four ready-to-use backgrounds in two brand looks, on dark:

- **neos.io:** navy to royal blue, big square tiles, cyan and yellow accents, pixel staircases.
- **sandstorm.de:** sand, coral and petrol, a field of rounded diamonds.

15d and 15e follow Blender loops by Ducky 3D, redrawn as 2D shaders. Many 3D looks come down to one simple shape
repeated densely, one accent hue on an almost monochrome base, soft light, a glow and grain. All of that fits in one
fragment shader.

## The patches

All four have the same frame:

```
Sequence ─trigger 0→ AudioAnalyzer (level: Average Volume × gain → Smooth, lesson 06)   [15b: the beat of lesson 05]
Smooth ─Next→ CustomShader_v2 ─trigger→ FullscreenRectangle
              level, CanvasInfo aspect, Timer time → uniforms;  the rest are SEL controls
```

- **15a mosaic:** `hash(cell)` gives every tile its own number: its shade, its breathing, its offset in the light.
  The level lights the tiles from the middle outwards with a ragged edge. In silence it is a calm mosaic.
- **15b hits:** a field of rounded diamonds (`diamond()`, a rounded square turned by 45°), each lit like a cushion from the
  top left. On every beat a ring of light runs out from a random place: the diamonds it passes swell, flash coral at the
  front and cool down to petrol behind it, a few glint in sand. Between beats a slow swell of light keeps it alive.
- **15d columns:** a dot mask (columns of overlapping dots) times a slow noise field, coloured by a heat scale:
  black → brown → warm → hot → almost white.
- **15e floor:** `z = 0.55 / (0.62 − y)` turns a screen position into a distance on the floor (2.5D: no 3D at all).
  Tiles near the wandering point light up (`prox`); the bevel catches the light from the top left; fog at the back.

## Cost

One pass over the frame each, a few dozen operations per pixel, plus one number a frame from the CPU (the level).
They cost the same at 9 or 30 tiles. That is lesson 13 again.

## Try this

- Swap the colours in SEL: 15d in cyan and blue is a neos.io version; 15a in sand and coral a sandstorm one.
- 15b: size 5 for big cushions, size 16 for a fine weave.
- 15e: reach 5 lights half the floor; speed 0 stops it.

## Show notes

- Backgrounds behind a speaker: keep them dark (lesson 04). 15a, 15d and 15e get bright when the room is loud: use
  them between talks and in music breaks, or turn `gain` down.
- Brand colours on screen: check them on the real projector or LED wall. Saturated blues and corals shift most.
