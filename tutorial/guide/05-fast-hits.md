# 05 · Fast hits

*Chapter 2 Slow & fast · patch `tutorial/show/2-dynamics/05-fast-hits` · ME STAGE* — [all lessons](../README.md)

![A coral and a petrol diamond outline, a little apart, around a sand dot, on a warm dark background](../img/05-fast-hits.png)

## What it shows

Hits on the beat: on every beat a badge (two diamond outlines and a dot, in the sandstorm.de colours) appears at
a random place, grows and fades in a third of a second.

## The patch

```
VarSetNumber "bpm" = 120 → 60000 ÷ bpm → Interval (ms)
Interval ─trigger→ TriggerRandomNumber_v2 (x) → TriggerRandomNumber_v2 (y) ─next→ SimpleAnim_v2.reset
Sequence ─trigger 0→ SimpleAnim_v2 (1 → 0 in 0.35 s) ─Next→ Transform (x, y, scale) → Sequence
    → Transform (−0.025, +0.025) → BasicMaterial coral  → Circle (4 segments, inner 0.82)
    → Transform (+0.025, −0.025) → BasicMaterial petrol → Circle (4 segments, inner 0.82)
    →                              BasicMaterial sand   → Circle (4 segments, radius 0.05)
SimpleAnim result → the three materials' alpha;  MapRange(1→0 to 0.6→1.6) → scale
```

## The envelope

Anything that should feel like a hit has an **envelope**: it jumps up (the attack, here instant) and decays (here
0.35 s). SimpleAnim_v2 is the simplest envelope: on `reset` it starts again from `start` and runs to `end` in
`duration`. The same number drives the opacity and, mapped, the size: the badge grows while it fades, so the eye
reads one event and not a blink. A Circle with 4 segments is a diamond; one Transform above the three shapes
places and scales them together, small Transforms below shift the two outlines apart.

| Decay | Feels like |
|---|---|
| 50–100 ms | a strobe, a click |
| 150–300 ms | a drum hit |
| 400–800 ms | a swell, a pad |

## Tempo

Interval fires every `interval` milliseconds; 60000 ÷ bpm is one beat. `bpm` is an SEL control, so the operator
sets it to the band's tempo. Better still, take the beat from the audio (lesson 07). A fixed clock drifts away from
any live drummer within seconds.

## Safety

**Never more than three full-screen flashes per second.** Fast bright flashes can trigger seizures in people with
photosensitive epilepsy (the broadcast limit, e.g. the Harding test, is three flashes per second, and large
saturated red flashes count even more). Prefer partial hits: rings, dots, lines, like here, and keep full-frame
flashes dim (lesson 07 uses 18 %).

## Cost

One badge (three small meshes), reused: every beat moves it and restarts the envelope, it is never created anew. Keep it that way: for many
simultaneous hits draw them instanced or in a shader (lesson 13), not as one mesh per hit. Interval and random numbers
are CPU work of nanoseconds.

## Try this

- Set `bpm` to 174 (drum and bass), then to 70: the same patch feels completely different.
- Change `duration` to 0.1 and 0.8.
- Replace the badge with a thin horizontal line (Rectangle 4 × 0.01) that only moves in y: a scanner.

## Show notes

- Random positions: TriggerRandomNumber draws a new number on every trigger. Chain two of them for x and y, and
  trigger the envelope after both, so the new position is set before the hit starts.
