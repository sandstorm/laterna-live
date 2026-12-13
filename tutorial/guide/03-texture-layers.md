# 03 · Texture layers

*Chapter 1 Basics · patch `tutorial/show/1-basics/03-texture-layers` · ME STAGE* — [all lessons](../README.md)

![A violet cloud fading to black at the edges](../img/03-texture-layers.png)

## What it shows

The most common way to build a background in cables: paint layers into a texture with ImageCompose, then draw the
texture over the whole frame.

## The patch

```
Sequence ─trigger 0→ ImageCompose_v4 ─Next→ Gradient_v2 (radial) ─Next→ SimplexNoise_v2 (multiply, 0.55)
         └trigger 1→ FullscreenRectangle_v2  ← texture_out of ImageCompose
Timer_v2 × 0.15 → SimplexNoise time
```

- **ImageCompose_v4** is a canvas in GPU memory, by default as big as the output. Every effect linked below its
  `Next` paints onto it in order, each with a **blend mode** (normal, add, multiply, screen, softlight, …) and an
  **amount**, like layers in Photoshop.
- **Gradient_v2**: three colours; Type X, Y, XY (diagonal) or Radial.
- **SimplexNoise_v2**: smooth noise. `scale` is how many blobs fit across; `time` moves through it. Multiplied over
  the gradient it makes darker patches.
- **FullscreenRectangle_v2** draws a texture over the whole frame (Fit, Cover or Stretch).

## Blend modes for show work

| Mode | Does | Use |
|---|---|---|
| normal | covers | a solid layer, text |
| multiply | darkens, black stays black | shadows, texture, masking |
| screen / add | brightens | light, glow, sparkles (add clips sooner) |
| softlight | contrast both ways, gently | moving light and shadow on a background |

## Try this

- Set the noise's blend mode to `add`: the background becomes cloudy light instead of shadow.
- Change `scale` to 10: the cloud becomes a texture, too busy behind a speaker.
- Add a second noise below the first (lesson 04 does this).

## Show notes

- An ImageCompose costs one full-screen pass per effect. A stack of 5–10 is fine on any GPU at 1080p, but the
  switcher's SEL strip shows each patch's cost: watch it on the show machine.
- For the LED wall, render the texture small on purpose (lesson 10).
