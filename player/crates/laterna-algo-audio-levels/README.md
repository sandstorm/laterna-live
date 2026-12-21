# laterna-algo-audio-levels

**How loud the bass, mids and highs are right now, and when they hit.**

Deterministic, with no effects outside itself: it does not open the sound card, read files or keep a clock. You hand it
samples; it hands back band levels and hit counts.
It keeps state between calls (`&mut self`): the same calls in the same order give the same results.

## Sound, briefly

A sound card delivers sound as **samples**: numbers between -1.0 and 1.0 that say where the speaker membrane is, many
thousand times per second. 48 kHz means 48,000 samples per second. Mono means one number per moment (for stereo,
average left and right first).

```
samples:  [ 0.00, 0.12, 0.31, 0.27, 0.05, -0.18, -0.33, -0.21, … ]   Vec<f32>, 48,000 per second

   0.3 ┤   ▄▆▅
   0.0 ┼─▂▄█  ▀▃─────▁▂      one swing of a sound wave, drawn from samples like the ones above
  -0.3 ┤        ▀▇▆
       └──────────────► time (about 1 ms)
```

The sound card hands them over in **blocks**, e.g. 480 samples (10 ms) at a time. In Rust that is a `&[f32]`:

```rust
// What a block looks like: 10 ms of a 100 Hz tone at 48 kHz (in reality it comes from cpal, a file, …)
let rate = 48000.0;
let block: Vec<f32> = (0..480).map(|i| (i as f32 / rate * 100.0 * std::f32::consts::TAU).sin() * 0.5).collect();
```

Hand them on as they arrive: any block size, as often as you get them.

## Core Idea

```
 samples (blocks) ──► Levels::push ──► every 10 ms: FFT of the last 1024 samples
                                          │
                                          ├─► bands  [bass, mid, high, all]  0..1, smoothed (attack, release)
                                          └─► hits   [counts]                 a band suddenly louder (kicks, snares)
```

It answers "how loud is it right now?" Fast and cheap. Good for values that pulse with the sound.

A level is relative: 1 = as loud as the loudest of that band in the last seconds, so a quiet room and a loud club both
reach 1.

## Input

Samples, as often as you get them, in any block size.

```rust
use laterna_algo_audio_levels::Levels;

let mut levels = Levels::new(48000.0); // the sample rate of what you will push
// whenever a block arrived:
levels.push(&block, 0.01, 0.3); // attack 10 ms (rise), release 300 ms (fall back)
```

## Output

Two reads, whenever you like.

```rust
let [bass, mid, high, all] = levels.bands(); // f32, 0..1: 1 = as loud as the loudest of the last seconds
let hits_before = levels.hits();              // [i64; 4]: how many hits (sudden rises: kicks, snares) so far
levels.push(&block, 0.01, 0.3);
if levels.hits()[0] > hits_before[0] {
    println!("kick! bass now {:.2}", levels.bands()[0]); // e.g. flash the screen
}
```

Beside the bands, for the sound as a whole:

```rust
use laterna_algo_audio_levels::{AutoGain, Meter};

let (mut gain, mut meter) = (AutoGain::default(), Meter::default());
gain.push(&block, 48000.0);                    // how much louder the block should be to be as loud as any other sound
meter.push(&block, 48000.0, gain.decibels());  // what a level meter shows of it
println!("{:+.0} dB, now at {:.0} dB{}", gain.decibels(), meter.decibels(), if meter.clipping() { ", too loud" } else { "" });
```

Bands: bass 30–150 Hz, mid 150–2000 Hz, high 2–12 kHz, all 30 Hz–12 kHz. The FFT is `rustfft`.
