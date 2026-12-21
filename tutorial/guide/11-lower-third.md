# 11 · Lower third

*Chapter 5 Keys · patch `tutorial/show/5-keys/11-lt-lower-third` · ME STAGE, KEY row* — [all lessons](../README.md)

![A navy bar with an orange edge, "Ada Lovelace" and "Analytical Engines"](../img/11-lt-lower-third.png)

## What it shows

A lower third (Bauchbinde) as a **key**: laid over whatever is on air, with a staged entrance from keyframes, an
exit animation the switcher waits for, and the name and role as text fields you type during the show.

## A key patch

- **MainLoop_v2 with Transparent on.** What the patch draws over the transparent clear is laid over the program,
  keyed by its alpha. The folder name starts with `lt-` (or `key-`), so the switcher puts it on the KEY rows.
- **In: keyframes.** The switcher restarts a key patch each time it goes on air (restart on take), so the timeline
  plays from 0 on every take.
- **Out: `onAir` / `outSeconds`.** The patch sets the variable `outSeconds` (0.6) and reads `onAir`. When the
  operator takes the key off, the switcher sets `onAir` to 0, keeps the key fully up for 0.6 s while the patch
  animates itself out, then removes it.
- **Text: variables.** `name` and `role` are VarSetString variables: text fields in the SEL strip. Typed while the key
  is off air they update live; while on air on Enter (no half-typed names on screen).

## The patch

```
VarSetNumber outSeconds = 0.6, onAir = 1;  VarGetNumber onAir → BoolAnim (Only False, 0.6 s, Cubic In) = out
Number (keyframes 0 → 1 at 0.5 s, Expo Out)                 = bar in
Number (0 until 0.25 s → 1 at 0.75 s, Cubic Out)            = name in
Number (0 until 0.5 s → 1 at 0.95 s, Cubic Out)             = role in
BoolAnim ─trigger→ Sequence → bar (width = bar in × out × 1.9), accent edge (alpha = out),
                              name, role (TextTexture → material texture; x slides with "in", alpha = in × out)
```

### Keyframes

In the editor, a port with a keyframe icon is animated: open the timeline (bottom panel) and you see the keys. Here
three **Number** ops carry the animation and everything else is computed from them. That keeps the choreography in
one place: three curves to retime, not twenty ports.

A staggered entrance (bar, then name, then role) reads calmer and more expensive than everything at once. Typical
timing: 0.3–0.6 s per element, 0.15–0.25 s apart, ease out (fast start, soft landing).

### Out

BoolAnim with `Direction: Only False` stays at 1 while `onAir` is 1 and runs to 0 in 0.6 s when it becomes 0. Every
visible part is multiplied by it. Out animations should be quicker and simpler than in animations: the audience
already knows what is leaving.

### Text

TextTexture_v6 renders text into a texture **when its Render is triggered**: link it into the frame's trigger chain
(here before each text's Transform), or it stays empty. It draws on the CPU, and only when the text changes (see Cost). A rectangle as wide as `Aspect × height` with pivot left
shows it, so long names just get wider.

## Cost

Text is drawn on the **CPU** (like a browser canvas) and uploaded as a texture, so TextTexture redraws only when the
text, font or size changes. The animation moves the rectangles that show the textures: position, width and alpha are
transform values and uniforms, free on the GPU. Never animate the text itself (a running counter, a ticker that
changes its string every frame): that redraws and uploads every frame. The keyframes are three numbers a frame on the
CPU.

## Try this

- In the switcher: arm KEY 1 with this patch, type a name in SEL, take it with AUTO, then OFF.
- Retime the keyframes in the editor: make the name come 0.1 s after the bar.
- Change the bar's colour and the accent to the event's colours; store them as a preset.

## Show notes

- Safe area: keep text inside the inner 90 % of the frame (here 0.2 units from the left edge); some screens crop.
- Contrast: white text on a dark bar is readable over any background, also over camera pictures in a hardware mixer
  (the key output carries the alpha, see `shows/showcase/show.json`).
- `shows/showcase/lowerthirds` has six production lower thirds built the other way: one shader per style.
