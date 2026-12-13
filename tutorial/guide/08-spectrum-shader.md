# 08 · Spectrum shader

*Chapter 3 Audio · patch `tutorial/show/3-audio/08-spectrum-shader` · ME STAGE* — [all lessons](../README.md)

![Blue LED segments above a floor line, their faint reflection below, low in silence](../img/08-spectrum-shader.png)

## What it shows

A mirrored spectrum as LED-meter bars standing on a floor line, with a faint reflection below, drawn by a small GLSL shader whose settings are controls in the switcher. In silence a
low shimmer keeps it alive.

## The patch

```
AudioAnalyzer_v2 ─FFT Array (0…255)→ ArrayToTexture_v2 (MONO, one row, float)
ArrayToTexture ─Next→ CustomShader_v2 ─trigger→ FullscreenRectangle
              Texture out → shader uniform fft;   Timer_v2 → uniform time
```

## The shader's uniforms are controls

CustomShader_v2 turns every `uniform` of its code into a port. The switcher shows the unlinked ones in the SEL strip,
and a comment on the uniform's line says how:

```glsl
UNI float bars; // range 8 96      → a slider from 8 to 96
UNI float gain; // range 0 4
UNI float idle; // range 0 0.3
UNI vec3 colLow; // color          → a colour picker
UNI vec3 colMid; // color
UNI vec3 colHigh; // color
UNI vec3 bg; // color
UNI float time; // hidden          → no control (it is linked anyway)
```

Two floats named `<something>X` / `<something>Y` become one XY pad (lesson 01's `posX`/`posY` would). Uniforms
starting with `_` are hidden too.

## Reading the spectrum

The FFT texture is one row; `texture(fft, vec2(u, 0.5)).r / 255.0` is the level at position u (0 = lowest band). The shader
uses only the lower half of the spectrum (`u × 0.5`, where music lives) and spreads the low bands with `pow(bar,
1.6)`: musical frequencies are logarithmic, so the bass would otherwise take one bar and the hi-hats twenty.

## Segments, colour and reflection

Each bar is cut into 28 segments (`fract(y * segs)`): a segment lights when it is below the level. Its colour comes
from its height: colLow → colMid → colHigh (neos.io blue, cyan, yellow). Below the floor line (30 % of the height) the
same bars are drawn upside down at 22 %: the reflection. A soft glow above loud bars and a light floor line finish it.

## Never black in silence

```glsl
level = max(level, idle * (0.6 + 0.4 * sin(time * 1.3 + bar * 17.0)));
```

In silence every bar still shows a low, slowly moving level. During a pause the screen looks waiting, not broken.

## Cost

The whole picture is **one GPU pass**: the shader runs for every pixel at once. The CPU's work is uploading the 512
FFT values as a one-row texture. The values go in raw (0 … 255, a float texture) and the shader scales them
(`/ 255.0 * gain`): an array op in between (MapRangeArray) would loop over all 512 values on the CPU every frame for
something the GPU does for free. 48 or 128 bars cost the same, since the cost is per pixel. A shader is often cheaper
than the twenty ops that would build the same picture from meshes.

## Try this

- Open the shader in the editor (CustomShader → Fragment Code), colour by frequency instead of height: use
  `bar` instead of `seg` where `c` is mixed. Save: the switcher reloads the patch.
- In the SEL strip: set `mirror` to 0, `bars` to 16 (bold, good for the LED wall), store both as presets.

## Show notes

- Keep shaders in the patch (CustomShader) or as ISF files (`*.fs`, the switcher plays them directly, with their
  inputs as controls). See `shows/neoscon-live/bigscreen` for full-screen ISF examples.
