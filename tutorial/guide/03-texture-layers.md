# 03 · Texture layers

*Chapter 1 Basics · patch `tutorial/show/1-basics/03-texture-layers` · ME STAGE* — [all lessons](../README.md)

![A royal blue cloud in big square tiles, fading to black at the edges](../img/03-texture-layers.png)

## What it shows

The most common way to build a background in cables: paint layers into a texture with ImageCompose, then draw the
texture over the whole frame.

## The patch

```
Sequence ─trigger 0→ ImageCompose_v4 ─Next→ Gradient_v2 (radial) ─Next→ SimplexNoise_v2 (multiply, 0.55) ─trigger→ Pixelate_v2 (16 × 9, 60 %)
         └trigger 1→ FullscreenRectangle_v2  ← texture_out of ImageCompose
Timer_v2 × 0.15 → SimplexNoise time
texture_out → VizTexture (the texture, in the editor)
```

- **ImageCompose_v4** is a canvas in GPU memory, by default as big as the output. Every effect linked below its
  `Next` paints onto it in order, each with a **blend mode** (normal, add, multiply, screen, softlight, …) and an
  **amount**, like layers in Photoshop.
- **Gradient_v2**: three colours; Type X, Y, XY (diagonal) or Radial.
- **SimplexNoise_v2**: smooth noise. `scale` is how many blobs fit across; `time` moves through it. Multiplied over
  the gradient it makes darker patches.
- **Pixelate_v2** repaints what is below it in big tiles (`width` × `height` tiles), mixed in by `Amount`: the
  mosaic of neos.io. Amount 1 = only tiles, 0 = none.
- **FullscreenRectangle_v2** draws a texture over the whole frame (Fit, Cover or Stretch).

## Why the gradient comes first

The layers paint in order, from top to bottom, each onto what is already there. The noise is set to **multiply**:
it does not bring colour of its own, it only darkens what lies below it (white noise keeps the colour, black noise
makes it black). So something has to be below it first: the gradient gives the colour, the noise then breaks it up
into drifting patches. Swap them and the noise multiplies onto an empty (black) canvas: black. Then the gradient
covers it completely (blend mode normal): you see only the gradient.

Rule: colour first (gradients, images), then the layers that change it (multiply, softlight, colour passes).

## Seeing a texture: VizTexture

**VizTexture** (Ops.Ui.VizTexture) shows a texture inside the editor, on the op itself. Link any texture port into
it to look at that step alone, without drawing it on the output. Set the noise's `Amount` to 0 and the VizTexture
shows the gradient alone. In the switcher it does nothing and costs nothing.

## Blend modes for show work

| Mode | Does | Use |
|---|---|---|
| normal | covers | a solid layer, text |
| multiply | darkens, black stays black | shadows, texture, masking |
| screen / add | brightens | light, glow, sparkles (add clips sooner) |
| softlight | contrast both ways, gently | moving light and shadow on a background |

## Cost

Every effect below ImageCompose is a full-screen pass on the GPU: its cost grows with the pixels (4K is four times
1080p), not with what it looks like. Five to ten passes are fine at 1080p on any current GPU. The texture stays on
the GPU from the first layer to the screen; nothing comes back to the CPU. ImageCompose is as big as the output by
default; set it smaller when the picture allows (lesson 10).

## Try this

- Set the noise's blend mode to `add`: the background becomes cloudy light instead of shadow.
- Change `scale` to 10: the cloud becomes a texture, too busy behind a speaker.
- Add a second noise below the first (lesson 04 does this).

## Show notes

- Watch the cost on the patch's button in the switcher (CPU and GPU ms per frame), on the show machine.
- For the LED wall, render the texture small on purpose (lesson 10).
