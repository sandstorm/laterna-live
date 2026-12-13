# 14 · Playing with logos

*Chapter 7 Playing with logos · patches `tutorial/show/7-logos/14a-logo-dots`, `14b-logo-light`,
`key-14c-logo-dissolve`, `key-14d-logo-morph` · ME STAGE (14b also on LED)* — [all lessons](../README.md)

| 14a Logo from dots | 14b Light inside |
|---|---|
| ![The NeosCon logo made of lilac-to-orange dots in a field of faint dust](../img/14a-logo-dots.png) | ![The Sandstorm logo filled with an orange-to-lilac wave, a soft glow around it](../img/14b-logo-light.png) |
| **key 14c Dissolve** | **key 14d Sponsor loop** |
| ![The Sandstorm logo half dissolved in, with a glowing edge](../img/key-14c-logo-dissolve.png) | ![The NeosCon logo small in the top right corner](../img/key-14d-logo-morph.png) |

## What it shows

Four ways to make the NeosCon and Sandstorm logos move, each one shader on the logo textures: two full-screen
loops for breaks and walk-ins, two keys to lay over the program. All four keep the CPU idle (lesson 13).

## The logo as a shape

Logos come in colours made for paper and websites: NeosCon's is navy (invisible on a dark screen), Sandstorm's is
white. All four shaders use only the logo's **alpha**, its shape, and colour it themselves with colour controls in
SEL. So both logos look right on the dark, in the show's colours, and any other logo works too: each logo is a
Texture_v3 with an unlinked File, an **image control** in SEL (pick or upload another one, lesson 12).

All four share three GLSL functions (at the top of each shader):

```glsl
// where a frame position (0..1) lies on the logo (0..1 inside): centred at pos, as wide as size × the frame
vec2 logoUV(vec2 tc, vec2 pos, float size, float aspect, float logoAspect);
float logoAlpha(sampler2D t, vec2 uv);                 // the shape, 0 outside the logo
float logoCover(sampler2D t, vec2 uv, float texels);   // how much of an area that many logo pixels wide is covered
```

`aspect` (the frame's, from CanvasInfo) and `logoAspect` (the image's, from Texture_v3) keep the logo undistorted
on any ME, 16:9 or the 3:1 LED wall. One gotcha: FullscreenRectangle's `texCoord` runs top to bottom, so each
shader first turns it upright: `vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);`.

## 14a · A logo from dots

A grid of dots (`dots` rows high, 90 by default: about 14 000 dots on 16:9). Each dot asks *is the logo here?*
and is drawn big and coloured if so, as faint dust if not.

- **Coverage, not a point.** A dot is far bigger than a logo pixel; asking only at its centre misses thin letters.
  `logoCover` reads the logo at the **mipmap level** as big as the dot: the logo pixels under the dot, averaged
  (the GPU made these levels once, at upload). A dot lights when a quarter of it is covered, so "CONFERENCE"
  survives.
- **The noise field.** Dots read the logo not at their own place but slightly off, through moving noise. Wide open
  at the start, the logo condenses out of the noise in 3 seconds (the patch restarts on take: it assembles each
  time). Every `hold` seconds the field opens a little while NeosCon flows over into Sandstorm (the two shapes mixed
  by `which`), and on every bass hit (`scatter`).
- Colours: `colA` → `colB` from left to right; `twinkle` lets each dot breathe at its own phase.

## 14b · Light inside the logo

The logo as a window: the two colours in a slow wave across it, bent by noise, and every `every` seconds a shine
sweeps across in 1.2 s. Calm enough for a 20-minute break.

**The glow costs nothing:** `textureLod(logo, uv, 5.5)` reads a small mipmap level (1/45 of the size) back at full
size: a blurred logo, without a blur pass. That is the cheapest glow there is; it works whenever the thing that
glows is a texture with mipmaps (`Filter: mipmap` on Texture_v3).

`pos` (an XY pad) and `size` place it; on the LED ME it fits the wall's 3:1 by itself.

## key 14c · Dissolve in and out

The logo appears through noise with a glowing orange edge, and leaves the same way.

```glsl
float n = smoothstep(0.25, 0.75, vnoise(g) * 0.7 + vnoise(g * 3.1 + 5.0) * 0.3);  // every point: a noise value
float shown = smoothstep(n - 0.015, n + 0.015, front);                           // shown once the front passed it
float edge = 1.0 - smoothstep(0.0, 0.1, abs(front - n));                         // glowing near the front
```

`progress` = keyframes in (0 → 1 in 1.4 s) × the out animation (`onAir`, 1 s): one number drives both
directions. Two noises added bunch up around 0.5, so the `smoothstep` spreads them over 0…1 again; without it the
dissolve would happen all at once in the middle. `grain` sets the size of the noise: 5 big chunks, 40 sand.

## key 14d · Sponsor loop

Two logos take turns in the corner, `hold` seconds each, with a 0.8 s change. `style` picks the change:

| style | Change | How |
|---|---|---|
| 0 | dissolve | each point swaps when `which` passes its noise value |
| 1 | pixelate | the lookup snaps to blocks that grow and shrink; the swap happens in the biggest blocks |
| 2 | glitch | some rows of the lookup are torn sideways for a moment |

Styles 1 and 2 never change the logos themselves, only **where the shader looks them up** (`tc`): a whole family of
transitions, each one line of code.

## Cost

One full-screen shader pass each, a few numbers a frame on the CPU (time, the bass level, progress, the controls).
The logo textures are decoded once and stay on the GPU with their mipmaps; coverage (14a) and glow (14b) read those
mipmaps instead of computing a blur. Doubling the dots in 14a costs nothing; doubling the output's pixels doubles
every patch's GPU time.

## Try this

- 14a: `dots` 40 (bold, for the LED wall) and 150 (fine); `scatter` 3 with music.
- 14a: upload your own logo in SEL, as a PNG with transparency.
- 14b: set `colA` and `colB` to the same colour and `shine` to 1.5: a classic metal sweep.
- 14c: `grain` 5 and 40. Take it on and off in the switcher (KEY 1, AUTO / OFF).
- 14d: try the three styles; put it on KEY 2 over lesson 04's background.
