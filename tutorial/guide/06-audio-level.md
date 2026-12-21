# 06 · Audio level

*Chapter 3 Audio · patch `tutorial/show/3-audio/06-audio-level` · ME STAGE* — [all lessons](../README.md)

![A pale blue circle in a dark blue halo (silence: the resting state)](../img/06-audio-level.png)

## What it shows

A circle, its halo and a thin yellow diamond (the neos.io colours) that grow with the loudness of the room's sound. The picture shows the resting state: silence.

## The patch

```
AudioInput_v3 ─Audio Out→ AudioAnalyzer_v2  (triggered every frame from the Sequence)
AudioAnalyzer Average Volume × 4 → Smooth (separate inc/dec: Dec factor 1.5, Inc factor 12)
Smooth result → MapRange (0…1 → 0.35…1.4) → scale of halo, core and diamond;  → VizNumber (to see the value)
```

- **AudioInput_v3** is the machine's audio input (the switcher uses the default input device: a line-in from the
  mixing desk is better than a microphone in the room).
- **AudioAnalyzer_v2** measures it whenever it is triggered: `Average Volume` is the loudness (the mean of the spectrum, 0 = silence; `RMS Volume` never drops below 0.5 in cables, it measures the raw samples around their middle value 128), `FFT
  Array` the spectrum (lesson 07), `Waveform Array` the wave.
- **Smooth** follows a value gradually. With `Separate inc/dec` it rises and falls at different speeds: the factor
  is how slow (higher = slower). Fast up, slow down is what our eyes expect from light. A lamp flares and glows out.
  Careful: in cables the names are swapped: `Dec factor` sets how fast it rises, `Inc factor` how fast it falls (the code
  divides a rise by the Dec factor). Here Dec factor 1.5 (up almost at once), Inc factor 12 (down slowly).
- **VizNumber** shows a number on the op in the editor: indispensable when tuning audio.

## How loud is loud

The level depends on the input: a desk feed at line level, a quiet talk, a loud band all give different numbers. Set
it in the switcher, not in the patch: a tap on the tempo in the top line opens the sound input with its `level`, one
for all scenes. Set it at the sound check, with the real sound system, so that the loudest part of the show just
reaches the top. How strongly one scene reacts is its first SEL fader, `audio` (0 % = not at all).

## Cost

The audio analysis (the FFT over the input) runs on the CPU, once a frame, for the whole patch: cheap, and the same
whether one or twenty ops use it. Picking single values (`Average Volume`, one band) costs nothing. Looping over the
whole spectrum with array ops every frame does cost CPU: send the array to the GPU as it is (lesson 08).

## Try this

- Watch the VizNumber in the editor while you clap, talk and play music.
- Set Inc factor and Dec factor both to 1: the circle jitters with every syllable, too nervous.
- Set Inc factor to 40: it hangs on after every loud moment, like a VU meter with a long release.

## Show notes

- Audio-reactive pictures must look good in silence too: speeches have pauses, bands tune up. Here silence is a small
  calm circle, a good resting state. Never make silence black.
- Map the level to things that tolerate jitter: size, brightness, glow. Mapping it to position makes things shake.
