# 02 · Time

*Chapter 1 Basics · patch `tutorial/show/1-basics/02-time` · ME STAGE* — [all lessons](../README.md)

![A big blue circle, a small orange dot and a tilted square](../img/02-time.png)

## What it shows

Three ways to move: a slow swing, a fast swing and a steady turn. Speed is a frequency.

## The patch

```
LFO_v4  0.1 Hz, 0.7…1.05      → Transform scale   (big circle: breathes once every 10 s)
LFO_v4  2 Hz triangle, ±0.45  → Transform posY    (small dot: bounces twice a second)
Timer_v2 × 36                 → Transform rotZ    (square: one turn every 10 s)
both LFOs                     → VizGraph          (their curves, in the editor)
```

- **LFO_v4** (low frequency oscillator) is a number that swings back and forth by itself, forever.
  - `Frequency`: swings per second (0.1 = one every 10 s).
  - `Range Min` / `Range Max`: where it turns.
  - `Waveform`: the shape. sine is smooth, triangle moves at even speed and turns sharply, ramp is a sawtooth
    (rises, then jumps back), square jumps between the two, random and smooth random wander.
  - `Phase`: shifts it in time, so two LFOs at the same frequency can swing one after the other.
- **Timer_v2** counts seconds since the patch started. Multiplied by 36 it is degrees: 360° in 10 s. A timer never
  goes back, so use it for things that keep going: rotation, scrolling, noise time.

## Seeing the numbers: VizGraph

**VizGraph** (Ops.Ui.VizGraph) plots up to eight numbers over time, inside the editor, on the op itself. Here it
shows the slow sine and the fast triangle. Link any number into it when something moves wrongly: you see at once
whether it swings, jumps or stands still. It draws nothing on the output and costs nothing in the switcher. Zoom in
on the patch if the graph is small.

## Slow and fast

| | Frequency | Period | Use |
|---|---|---|---|
| slow | 0.01–0.2 Hz | 5–100 s | backgrounds, talks, waiting loops |
| medium | 0.3–1 Hz | 1–3 s | idle motion of keys, logos |
| fast | 1–4 Hz | ¼–1 s | accents, music |
| tempo | bpm / 60 Hz | one beat | anything that should feel musical |

Slow and fast in one picture gives depth: the eye follows the fast element and feels the slow one.

## Cost

LFOs and timers compute one number a frame on the CPU: free. This is the pattern for everything that follows: the
CPU computes a handful of numbers (time, levels, envelopes), the GPU applies them to every vertex and pixel.

## Try this

- Set the slow LFO to 1 Hz: it stops breathing and starts nervously pulsing. That is the difference between a
  background and an effect.
- Set the fast LFO's Waveform to sine: the bounce turns into floating. Watch the curve change in the VizGraph.
- Replace the Timer's × 36 with × 360: one turn a second. Fast rotation reads as a spinner, not as a scene.

## Show notes

- Patch time starts at 0 each time the switcher restarts the patch: keys (lesson 11) start from the beginning on
  every take. A background keeps running (no restart), so its time just keeps growing.
- For movement locked to the music, multiply time by bpm / 60 (lesson 05) or use the audio (lessons 06–08).
