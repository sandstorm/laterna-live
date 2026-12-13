# 12 · Logo bug

*Chapter 5 Keys · patch `tutorial/show/5-keys/12-key-logo-bug` · ME STAGE, KEY row* — [all lessons](../README.md)

![The NeosCon logo in white with a soft shadow in the top right corner, three cyan pixel squares stepping down to its left](../img/12-key-logo-bug.png)

## What it shows

A corner logo (a "bug" in broadcast language) as a key: it pops in with an overshoot, breathes very slightly while
on air and shrinks away when taken off. The image is a control: the operator can pick another logo or upload one.

## The patch

```
VarSetNumber outSeconds = 0.4;  onAir → BoolAnim (Only False) = out
Number (keyframes 0 → 1 in 0.7 s, Back Out)  ×  LFO_v4 (0.05 Hz, 0.985…1.015)  ×  out  → Transform scale
Texture_v3 "logo.png" (mipmap) → CustomShader_v2 (logo, logoAspect; scale, appear = the keyframes, fade = out)
out ─trigger→ CustomShader_v2 → FullscreenRectangle
```

- **Back Out** easing overshoots the target a little and settles: a friendly pop. Use it for small things (logos,
  icons); on big things it looks like a bounce.
- **Idle motion:** while on air the logo breathes by ±1.5 % once every 20 s. Nobody sees it move, but a perfectly
  still logo over moving video looks pasted on.
- **From the corner:** the shader puts the logo's top right corner at the safe area (3.5 % in) and scales it from
  there, so it never leaves the safe area. Its height comes from the image's aspect: any logo fits.
- **The shape, not the colours:** the shader uses only the logo's alpha and paints it in `col` (SEL). A dark logo
  works on a dark programme without a plate; no light version needed.
- **A soft shadow:** a blurred copy of the logo (a small mipmap level, made once at upload) darkens what is behind it,
  so the logo stays readable over a bright programme. `shadow` 0 turns it off.
- **The pixel staircase:** three squares in `accent` step down left of the logo, like the corners on neos.io. They
  pop in one after the other while the logo appears.

## The image is a control

The Texture_v3 `File` port is not linked, so the switcher shows it in the SEL strip as an **image control**:
thumbnails of the images in the patch's folder and in the show's `images/` folder, plus an upload button. A logo
uploaded from the iPad lands in `tutorial/show/images/` and can be chosen in every patch with an image control.

## Cost

The image is decoded on the CPU and uploaded once, then lives on the GPU; choosing another image in SEL loads it
again, which is fine between takes, never per frame. Mipmaps (`Filter: mipmap`) are computed once at upload and make
the scaled-down logo smooth at no cost per frame. Pop-in, breathing and the out animation are one scale and one alpha:
free. The shader is one pass with a few texture reads per pixel: far below a millisecond.

## Try this

- Upload another logo in SEL and take the key again.
- Change the keyframes to Elastic Out: playful. Back to Back Out for a conference.
- Set the LFO's range to 0.9…1.1: now you see it pulse, too much for a bug that stays on for an hour.

## Show notes

- Logos as PNG with transparency, at least twice the size they are shown at (here about 0.22 × 480 = 105 px high
  at 1080p: a 256-px-high PNG is plenty). Only the shape counts here, so any colour version will do.
- A bug stays on for a long time. Keep it calm and not too bright (try `col` a light grey instead of white), so it does not burn into
  the audience's eyes, or into old screens.
