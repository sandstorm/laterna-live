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

## Public interface

- **`Detector::new(sample_rate)`**, `push(&samples, attack_s, release_s)`; `levels: [f32; 4]` (bass, mid, high,
  all), `hits: [i64; 4]` (counts so far), `rate`.
- **`Net::new()`**, `estimate(&sound, rate, known_bpm) -> Option<Estimate>` over the last `MEMORY` seconds;
  `Estimate { bpm, ago, confidence, in_bar }` (`ago`: seconds from the last beat to the newest sample).
- **`Tempo::default()`**: `heard(estimate, now)`, `tap(now)`, `set(now, bpm)`, `scale(now, 2.0 | 0.5)`, `resync(now)`
  (now is the one), `known()` (the detected tempo without ×2 / ÷2); fields `grid`, `auto`, `factor`, `confidence`.
- **`Grid { bpm, at, beat }`**: `beat(t)` is the beat position at time `t` (whole numbers are beats, multiples of 4
  the one); `tempo(t, bpm)` changes the tempo at the same position.

```rust
use laterna_algo_beat::{Net, Tempo, MEMORY};

let (net, mut tempo) = (Net::new()?, Tempo::default());
// once a second, with the last MEMORY seconds of mono sound at 48 kHz:
let e = net.estimate(&last_seconds, 48000.0, tempo.known());
tempo.heard(e, now);
if let Some(g) = tempo.grid {
    println!("{:.1} bpm, beat {:.2}", g.bpm, g.beat(now));
}
```

The network files are compiled in (`include_bytes!`, about 10 MB).
