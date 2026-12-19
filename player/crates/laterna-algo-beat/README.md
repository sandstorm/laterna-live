# laterna-algo-beat

**Tempo, bar and band levels from sound.**

This is a pure (side-effect-free) algorithm.

## Core Idea

```
 audio input (mono f32, e.g. 48 kHz)
      │
      ├──── every block ─────► Detector ──► levels [bass, mid, high, all] 0..1, hits (kicks)
      │                                      fast, cheap: drives values that pulse with the sound
      │
      └── last 12 s (MEMORY) ─► Net ──────► Estimate { bpm, ago, confidence, in_bar }
          about once a second   (Beat This!     slow (0.1–0.2 s), so on a thread of the caller
                                 network)              │
                                                       ▼
                         TAP, ×2, ÷2, RESYNC ──► Tempo ──► Grid { bpm, at, beat }
                         (from the user)         trusts an estimate        │
                                                 only when it is clear     ▼
                                                                  grid.beat(t): beat position at t
                                                                  (0, 4, 8 … = the one; 3.5 = between beats 4 and 1)
```

## Input

The crate does not open the sound card: you read samples from wherever you get them (cpal, a file, a test) and
hand them over. Two calls take sound, each at its own pace:

- **`detector.push(&samples, attack_s, release_s)`**: whenever new samples arrived, any number of them (mono
  `f32`, at the rate given to `Detector::new(rate)`). The detector collects them and analyses every 10 ms of
  sound (1024-sample window), however big your blocks are. The switcher polls its audio input every 5 ms and
  pushes what came since the last time.
- **`net.estimate(&last_12_s, rate, tempo.known())`**: about once a second, the last `MEMORY` (12) seconds of the
  same samples. It takes 0.1–0.2 s, so call it on a thread of its own; the switcher hands the copy over a channel.
- **Time** as seconds on your clock (`now`: when the newest sample came; `t`: the frame's time). The crate has no
  clock of its own.
- **The user**, optional: `tempo.tap(now)`, `set(now, bpm)`, `scale(now, 2.0 | 0.5)`, `resync(now)` (now is the one).

## Output

- **`detector.levels`**: `[bass, mid, high, all]`, each 0..1 of the loudest of the last seconds.
  **`detector.hits`**: how many hits (kicks) each band had so far; count the difference to react to one.
- **`Estimate { bpm, ago, confidence, in_bar }`** from the network: tempo, seconds since the last beat it heard,
  how sure it is, which beat of the bar that was.
- **`tempo.grid`**: `Some(Grid { bpm, at, beat })` once a tempo is trusted. `grid.beat(t)` is the beat position at
  any time `t`: whole numbers are beats, multiples of 4 the one. `tempo.confidence` says how sure the last
  estimate was.

## Example: beat and levels from an audio input

```rust
use laterna_algo_beat::{Detector, Net, Tempo, MEMORY};

// Setup. Net::new loads the compiled-in network; it fails only when the model does not load.
let net = Net::new()?;
let mut tempo = Tempo::default(); // auto: follows what the network hears
let mut detector = Detector::new(48000.0);
let mut memory: Vec<f32> = Vec::new(); // the last MEMORY seconds, for the network

// For every block of samples from the sound card (e.g. 480 samples = 10 ms):
detector.push(&block, 0.01, 0.3); // attack 10 ms, release 300 ms
memory.extend_from_slice(&block);
let keep = (MEMORY * 48000.0) as usize;
if memory.len() > keep {
    memory.drain(..memory.len() - keep);
}
let [bass, _mid, _high, _all] = detector.levels; // 0..1, e.g. scale a shape with bass

// About once a second (the switcher does this on a thread of its own: it takes 0.1–0.2 s).
// `now` is the time of the newest sample, in seconds on your clock.
let estimate = net.estimate(&memory, 48000.0, tempo.known());
tempo.heard(estimate, now);

// The operator taps the tempo or says where the one is:
tempo.tap(now);
tempo.resync(now);

// Per frame, at the frame's time t:
if let Some(grid) = tempo.grid {
    let beat = grid.beat(t); // 12.25 = a quarter after the 13th beat
    let pulse = 1.0 - beat.fract(); // 1 on the beat, falling to 0 before the next
    let on_the_one = beat.rem_euclid(4.0) < 1.0; // first beat of the bar
    println!("{:.1} bpm, beat {:.2}, pulse {:.2}, one {}", grid.bpm, beat, pulse, on_the_one);
}
```

The network files are compiled in (`include_bytes!`, about 10 MB).
