# 10 · LED wall

*Chapter 4 Rooms & walls · patch `tutorial/show/4-rooms/10-led-wall` · ME LED (the wall, 768 × 256), or STAGE (a preview of it)* — [all lessons](../README.md)

![Chunky diagonal stripes in cyan, magenta and orange, 96 × 32 blocks](../img/10-led-wall.png)

## What it shows

A pattern made for a low-resolution LED wall: rendered at 96 × 32 and blown up with crisp blocks. The NeosCon wall
is three panels of 256 × 256 = 768 × 256 pixels. On the ME LED it fills the picture; on the 16:9 screen of STAGE it shows as a 3:1 band, as on the wall.

## The patch

```
ImageCompose (Manual 96 × 32, filter nearest)
  → Gradient_v2 (cyan → magenta → orange, ~75 %)
  → SimplexNoise_v2 (multiply, time × 0.25)
  → Stripes_v4 (black, 9 stripes, offset with time)
  → GridTexture_v2 (3 × 1 cells, green lines; Amount = VarSetNumber "panels" = 0)
→ FullscreenRectangle (Scale: Stretch)
```

## Why small

On a wall of 768 × 256 LEDs seen from 20 metres, fine detail does not survive: 1-pixel lines flicker as they move
(aliasing), gradients across few pixels band, and cameras filming the wall see moiré. Instead of fighting that,
**render at a fraction of the wall's resolution on purpose** and scale up with `filter: nearest`: every block is 8 × 8
LEDs and stays perfectly crisp, a look that belongs to LED walls.

`Fit` makes the 96 × 32 texture fill a 768 × 256 wall exactly (both are 3:1) and keeps its shape on any other screen.

## Brightness and colour

- LED walls are far brighter than projectors. Keep the maximum around 60–80 % (the gradient's colours here are at
  75–80 %) and set the wall's own brightness with the technician; full white on an LED wall at night is painful.
- LEDs have real black. Use it: half of this pattern is black stripes. Black is also free (no power, no heat).
- Saturated colours look great on LEDs; pastel and grey tones often look dull or tinted.

## Panels

`panels` (SEL control) draws the three panels' borders in green. Use it once on site to check the wall's mapping:
are the panels in the right order, is anything mirrored or cut off? Then set it back to 0 (store a preset).

## Cost

Rendering at 96 × 32 makes every effect almost free: 3 072 pixels per pass instead of 196 608 at the wall's size,
or two million at 1080p. Only the final Stretch to the wall runs at full size. Small textures are the LED wall's look
and its performance at once.

## Try this

- Set ImageCompose to 192 × 64 (4 × 4 blocks) and 768 × 256 (no blocks): compare from across the room.
- Change Stripes' `Num` to 30 at 768 × 256: watch the moiré.
- Design per panel: three square motifs next to each other read better than one wide picture across the seams.

## Show notes

- In a real show the wall gets an ME of its own at 768 × 256, sent to the wall's HDMI input (see
  `shows/neoscon-live/show.json`).
- Test fast movement on the real wall: LED panels with low refresh rates show flicker on camera.
