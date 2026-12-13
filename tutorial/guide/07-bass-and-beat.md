# 07 · Bass and beat

*Chapter 3 Audio · patch `tutorial/show/3-audio/07-bass-and-beat` · ME STAGE* — [all lessons](../README.md)

![A thin ring on a very dark violet (silence)](../img/07-bass-and-beat.png)

## What it shows

Three things listening to different parts of the sound: a ring breathing with the bass, a dot flickering with the
hi-hats, and a dim violet wash on every beat.

## The patch

```
AudioAnalyzer_v2 (FFT 1024) ─FFT Array→ ArrayGetNumber index 2 ÷ 255 = bass (0…1)
bass → Smooth (factor 30) = average
bass > average + threshold (VarSetNumber "threshold" = 0.12) → GreaterThan → TriggerChangedTrue = beat
beat → SimpleAnim_v2.reset (1 → 0 in 0.4 s) × 0.18 → alpha of a full-frame violet rectangle
bass → Smooth (1 up, 6 down) → MapRange → ring scale
FFT index 200 → MapRange → scale of the centre dot
```

## Bands

The **FFT Array** splits the sound into bands: index 0 is the lowest. With FFT size 1024 at 48 kHz each index is
about 47 Hz wide, values 0–255:

| Index | Frequency | Instruments |
|---|---|---|
| 1–3 | 50–150 Hz | kick drum, bass |
| 5–20 | 250 Hz–1 kHz | voice, guitars, snare body |
| 40–100 | 2–5 kHz | presence, snare crack |
| 150–300 | 7–14 kHz | hi-hats, cymbals, air |

## A beat

A beat is the bass jumping above *its own recent average*, not above a fixed level: the same patch then works for a
quiet acoustic set and a loud DJ. `threshold` (SEL control) is how far above: lower gives more beats.
TriggerChangedTrue fires once when the comparison becomes true, so one kick gives one trigger, not one per frame.

## Cost

Two single values out of the FFT array, a smoothing and a comparison: a few numbers a frame on the CPU, free. The wash
is one rectangle with a changing alpha (a uniform), the ring a scaled Transform: no geometry rebuilt.

## Try this

- Lower `threshold` to 0.04 and raise it to 0.3 while music plays.
- Change the bass index from 2 to 1 for deep electronic music, or to 4 for rock.
- Use the beat to step something instead of flashing: link it to a TriggerCounter and pick colours from a palette.

## Show notes

- Test with the actual music of the show and through the actual input. Office laptop microphones hear almost no bass.
- The wash is 18 % and decays in 0.4 s: a pulse you feel more than see. Full-white beat flashes are tiring after a
  minute and unsafe above three per second (lesson 05).
