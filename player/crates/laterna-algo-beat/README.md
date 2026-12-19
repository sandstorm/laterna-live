# laterna-algo-beat

Tempo, bar and band levels from sound: samples in, numbers out. The switcher's beat (`src/live/beat.rs` in the
binary) feeds it the audio input and keeps what it finds; the values that follow the beat (`Follow`) are worked
out there.

Rule of the `algo` group: no files, sockets, devices, GL, global state or clock of its own; no crate of ours. Every
time is an argument. One exception to "no threads": the network's inference runs on a pool of two threads that
`rten` owns (`Net::new`), compute only, no lifecycle to manage.

## What it hides

- The level detector: a 1024-sample Hann window every 10 ms, the bands bass / mid / high / all, each 0..1 of the
  loudest of the last seconds, smoothed by attack and release; hits (a band getting louder fast: the kicks).
- The "Beat This!" network (small model, `models/`, MIT; see models/README.md): the sound resampled to 22050 Hz
  (`rubato`), a mel spectrogram and the beat / downbeat network run with `rten`, an even grid laid over the result.
  About 0.1 to 0.2 s of work for 12 s of sound (`MEMORY`).
- Following a tempo: when a new estimate is trusted (`CLEAR`, `SURE`), how fast tempo and phase move, when the one
  of the bar changes; TAP (stray taps don't turn the detection off), ×2 / ÷2, RESYNC.

## The idea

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
                         (the operator)          trusts an estimate        │
                                                 only when it is clear     ▼
                                                                  grid.beat(t): beat position at t
                                                                  (0, 4, 8 … = the one; 3.5 = between beats 4 and 1)
```

Only `Grid::beat(t)` is needed per frame: it is arithmetic on three numbers, so any thread can ask it at any
time. The network only moves the grid when it hears the same thing for a while.

## Public interface

- **`Detector::new(sample_rate)`**, `push(&samples, attack_s, release_s)`; `levels: [f32; 4]` (bass, mid, high,
  all), `hits: [i64; 4]` (counts so far), `rate`.
- **`Net::new()`**, `estimate(&sound, rate, known_bpm) -> Option<Estimate>` over the last `MEMORY` seconds;
  `Estimate { bpm, ago, confidence, in_bar }` (`ago`: seconds from the last beat to the newest sample).
- **`Tempo::default()`**: `heard(estimate, now)`, `tap(now)`, `set(now, bpm)`, `scale(now, 2.0 | 0.5)`, `resync(now)`
  (now is the one), `known()` (the detected tempo without ×2 / ÷2); fields `grid`, `auto`, `factor`, `confidence`.
- **`Grid { bpm, at, beat }`**: `beat(t)` is the beat position at time `t` (whole numbers are beats, multiples of 4
  the one); `tempo(t, bpm)` changes the tempo at the same position.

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
