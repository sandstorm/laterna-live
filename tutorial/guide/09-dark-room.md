# 09 · Dark room

*Chapter 4 Rooms & walls · patch `tutorial/show/4-rooms/09-dark-room` · ME STAGE* — [all lessons](../README.md)

![Thin violet lines fanning out with a soft glow on black](../img/09-dark-room.png)

## What it shows

How to look bright in a dark hall without lighting it up: thin lines with a glow, most of the frame black.

## The light budget

In a dark hall the screen is the brightest thing in the room. A big bright area blinds the people looking at it,
lights up the stage (and the speaker's face from behind) and kills the room's mood. Think of a budget: the
**average** brightness of the frame stays low, and the light goes into thin lines and small shapes. Glow makes
them look brighter than they are.

## The patch

```
Sequence ─trigger 0→ RenderToTexture_v3 → ClearColor (opaque black) → Sequence → 5 × (Transform → Material → thin Rectangle)
         ─trigger 1→ ImageCompose 480 × 270 (base: the lines) → Blur (amount 6) → RgbMath (c × 3) = the halo
         ─trigger 2→ ImageCompose (base: the lines) → DrawImage (the halo, add) → Vignette_v3
         ─trigger 3→ FullscreenRectangle
```

- **RenderToTexture_v3** draws meshes into a texture instead of the screen, so effects can work on them.
- **Opaque black first.** The lines are drawn over an opaque black ClearColor. On a transparent texture the blur
  would spread the lines' alpha thin, and the halo would vanish when added.
- **Glow = blurred copy, brightened, added.** The sharp lines stay as they are; the halo, made at a quarter of the
  size (see Cost), goes on top with blend mode `add`. That gives a bright core and soft light around it.
- **Vignette** (Radius 0.1, Sharp 0.5): the edges go black, so no light spills onto the stage's edges.

## Cost

The expensive part of a glow is the blur: its cost grows with the pixels × the blur radius. So the glow is made at a
**quarter of the size** (480 × 270: a sixteenth of the pixels) with a quarter of the radius (6 instead of 24), and
scaled up when added. About sixty times cheaper, and a halo has no detail to lose. The five lines are drawn by a
Sequence: fine for five, for hundreds use instancing (lesson 13). RenderToTexture costs one more full-size texture
in GPU memory and one pass.

## Try this

- Make the lines 0.1 thick (Rectangle height): the same glow now lights the whole room.
- Set RgbMath to 8: neon. Set it to 1: subtle.
- Turn the Vignette's Strength to 0 and look at the corners on a projector.

## Show notes

- Projectors cannot show black: what they show as black is their own grey. The darker your content, the more that
  grey shows. Avoid large flat dark-grey areas, use texture or real darkness with the vignette.
- Haze in the room (fog machines) catches projector light in the air. Then less is even more.
- The same patch on an LED wall: LEDs do show real black, but thin lines alias (lesson 10).
