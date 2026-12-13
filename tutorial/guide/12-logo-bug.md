# 12 · Logo bug

*Chapter 5 Keys · patch `tutorial/show/5-keys/12-key-logo-bug` · ME STAGE, KEY row* — [all lessons](../README.md)

![The NeosCon logo on a light plate in the top right corner (transparent around it)](../img/12-key-logo-bug.png)

## What it shows

A corner logo (a "bug" in broadcast language) as a key: it pops in with an overshoot, breathes very slightly while
on air and shrinks away when taken off. The image is a control: the operator can pick another logo or upload one.

## The patch

```
VarSetNumber outSeconds = 0.4;  onAir → BoolAnim (Only False) = out
Number (keyframes 0 → 1 in 0.7 s, Back Out)  ×  LFO_v4 (0.05 Hz, 0.985…1.015)  ×  out  → Transform scale
Texture_v3 "logo.png": Aspect Ratio × 0.22 = logo width
out ─trigger→ Sequence → plate (light, width + 0.08, alpha = out × 0.9) → logo (texture, height 0.22, pivot right / top)
```

- **Back Out** easing overshoots the target a little and settles: a friendly pop. Use it for small things (logos,
  icons); on big things it looks like a bounce.
- **Idle motion:** while on air the logo breathes by ±1.5 % once every 20 s. Nobody sees it move, but a perfectly
  still logo over moving video looks pasted on.
- **Pivot right / top** at the frame's top-right corner: the logo scales from the corner, not from its middle, so it
  never leaves the safe area.
- **Width from the image's aspect**: any logo fits at the same height.
- **A plate** behind it: this logo is dark, the programme behind it is dark. A light plate at 90 % keeps it readable
  over anything. With a white logo, drop the plate or make it dark.

## The image is a control

The Texture_v3 `File` port is not linked, so the switcher shows it in the SEL strip as an **image control**:
thumbnails of the images in the patch's folder and in the show's `images/` folder, plus an upload button. A logo
uploaded from the iPad lands in `tutorial/show/images/` and can be chosen in every patch with an image control.

## Cost

The image is decoded on the CPU and uploaded once, then lives on the GPU; choosing another image in SEL loads it
again, which is fine between takes, never per frame. Mipmaps (`Filter: mipmap`) are computed once at upload and make
the scaled-down logo smooth at no cost per frame. Pop-in, breathing and the out animation are one scale and one alpha:
free.

## Try this

- Upload another logo in SEL and take the key again.
- Change the keyframes to Elastic Out: playful. Back to Back Out for a conference.
- Set the LFO's range to 0.9…1.1: now you see it pulse, too much for a bug that stays on for an hour.

## Show notes

- Logos as PNG with transparency, at least twice the size they are shown at (here about 0.22 × 480 = 105 px high
  at 1080p: a 256-px-high PNG is plenty). Ask for a light version for dark backgrounds, or use a plate as here.
- A bug stays on for a long time. Keep it calm and not too bright (the plate is at 90 %), so it does not burn into
  the audience's eyes, or into old screens.
