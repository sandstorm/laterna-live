# 04 · Slow background

*Chapter 2 Slow & fast · patch `tutorial/show/2-dynamics/04-slow-background` · ME STAGE* — [all lessons](../README.md)

![A dark navy background with soft lighter clouds](../img/04-slow-background.png)

## What it shows

A background you can leave running behind a 45-minute talk: alive, but nobody notices it moving.

## The patch

```
VarSetNumber "speed" = 0.03 → Timer × speed → noise 1 time;  × 1.7 → noise 2 time
ImageCompose → Gradient_v2 (XY, NeosCon navy, Oklab)
             → SimplexNoise_v2 (scale 1.6, 3 harmonics, softlight 0.7)
             → SimplexNoise_v2 (scale 4, screen 0.12)
             → Pixelate_v2 (24 × 13.5, 25 %: big soft tiles, only just visible)
             → Grain (0.05, animated)
             → Vignette_v3 (radius 0.25, aspect 9/16)
→ FullscreenRectangle
```

## Why each layer

- **Gradient in Oklab.** Interpolating colours in Oklab instead of RGB gives even steps and no muddy grey in the
  middle of navy → violet.
- **Two noise layers, two speeds.** One noise moving alone looks like a screensaver. A big slow one (light and
  shadow) and a small faster one (texture) at 1.7× the speed never line up the same way twice: organic.
- **Grain.** A dark 8-bit gradient on a 6-metre projection shows bands, visible steps between shades. 5 % of
  animated grain breaks the steps up; you do not see the grain, you see that the steps are gone (dithering).
- **Vignette.** Dark edges keep projector light off the stage's edges and make the screen's border disappear in
  the dark hall. `Aspect` 0.5625 (9 ÷ 16) keeps it round on 16:9.

## The speed control

`speed` is a patch variable, so it is a control in the switcher's SEL strip. At 0.03 the noise drifts about its own
size in a minute. Store two presets: "talk" (0.02) and "break" (0.08, livelier while people walk around).

## Cost

Five GPU passes, a handful of numbers on the CPU: cheap at any size. A noise's harmonics are octaves computed per
pixel, so three harmonics cost about three times one (the big noise has three, the small one two). The cheapest way to make this even
lighter for a long show: render the ImageCompose at half size, a soft background loses nothing.

## Try this

- Set `speed` to 0.3 in the SEL strip: now it moves like water. Fine for a break slide, too much behind a speaker.
- Turn the Grain off (Amount 0) and look at a dark area on a big screen.
- Change the gradient's colours to the event's palette; keep the brightest colour below about 30 % brightness.

## Show notes

- **Brightness budget:** a background behind a speaker should stay under about 20–30 % average brightness. Measure by
  eye from the back of the hall, not on your laptop.
- A slow background is usually PGM for a long time: put it in a group with restart off, so it is not restarted on
  take and its time just keeps running.
