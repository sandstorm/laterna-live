# laterna-algo-beat

**Tempo, bar and band levels from sound.**

This is a pure (side-effect-free) algorithm: it does not open the sound card, read files or keep a clock. You hand it
samples and times; it hands back numbers.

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

In the switcher, `laterna-base-media`'s audio input collects the samples, and the beat thread
(`player/src/live/beat.rs`) takes what arrived every 5 ms and passes it on.

## Core Idea: two separate tools

The crate has **two independent parts**. They share nothing but the samples you give them; use one, the other or both.

```
 samples (blocks)
   │
   ├── every block ─────► A  Detector::push ──► levels [bass, mid, high, all]  0..1
   │                                         └► hits   [counts]  (kicks, snares)
   │
   └── last 12 s, 1×/s ─► B  Net::estimate ──► Tempo::heard ──► tempo.grid ──► grid.beat(t)
                             (neural net,       (trusts it or     (bpm + where     (beat position
                              0.1–0.2 s)         not; TAP, ×2)     beat 0 was)      at any time t)
```

- **A** answers "how loud is it right now?" Fast and cheap. Good for values that pulse with the sound.
- **B** answers "where in the beat are we?" Slow to find, then cheap to ask: `grid.beat(t)` is plain arithmetic,
  so every frame can ask it.

## A: levels and hits (`Detector`)

Input: samples, as often as you get them, in any block size.

```rust
use laterna_algo_beat::Detector;

let mut detector = Detector::new(48000.0); // the sample rate of what you will push
// whenever a block arrived:
detector.push(&block, 0.01, 0.3); // attack 10 ms (rise), release 300 ms (fall back)
```

Output: two fields, read whenever you like.

```rust
let [bass, mid, high, all] = detector.levels; // f32, 0..1: 1 = as loud as the loudest of the last seconds
let hits_before = detector.hits;               // [i64; 4]: how many hits (sudden rises: kicks, snares) so far
detector.push(&block, 0.01, 0.3);
if detector.hits[0] > hits_before[0] {
    println!("kick! bass now {:.2}", detector.levels[0]); // e.g. flash the screen
}
```

Bands: bass 30–150 Hz, mid 150–2000 Hz, high 2–12 kHz, all 30 Hz–12 kHz.

## B: the beat (`Net` → `Tempo` → `Grid`)

Input: the **last 12 seconds** (`MEMORY`) of the same samples, about once a second, and the time on your clock.
The crate keeps no sound itself: live, you keep a rolling 12 s (below); for a file, pass any 12 s of it directly.

```rust
use laterna_algo_beat::{Net, Tempo, MEMORY};

let net = Net::new()?;            // loads the compiled-in network (about 10 MB)
let mut tempo = Tempo::default(); // follows what the network hears

// keep the last 12 s of samples:
let mut memory: Vec<f32> = Vec::new();
memory.extend_from_slice(&block);
let keep = (MEMORY * 48000.0) as usize;
if memory.len() > keep {
    memory.drain(..memory.len() - keep);
}

// about once a second; it takes 0.1–0.2 s, so do it on a thread of its own.
// `now` = when the newest sample came, in seconds on your clock.
let estimate = net.estimate(&memory, 48000.0, tempo.known()); // Option<Estimate>
tempo.heard(estimate, now); // takes it only when it is clear (confidence)

// the user can help: TAP, ×2 / ÷2, "now is the one"
tempo.tap(now);
tempo.scale(now, 2.0);
tempo.resync(now);
```

Output: `tempo.grid`, once a tempo is trusted (`None` before). Ask it at any time `t`:

```rust
if let Some(grid) = tempo.grid {
    let beat = grid.beat(t);                     // f64: 0.0, 1.0, 2.0 … are beats; 12.25 = a quarter after beat 12
    let pulse = 1.0 - beat.fract();              // 1 on the beat, falling to 0 just before the next
    let first_of_bar = beat.rem_euclid(4.0) < 1.0; // beats 0, 4, 8 … are "the one"
    println!("{:.1} bpm, beat {:.2}, pulse {:.2}, one {}", grid.bpm, beat, pulse, first_of_bar);
}
```

```
beat(t):  0.0      1.0      2.0      3.0      4.0      5.0  …
          │ one    │        │        │        │ one    │
pulse:    █▆▄▂     █▆▄▂     █▆▄▂     █▆▄▂     █▆▄▂     █▆▄▂
```

`tempo.confidence` (0..1) says how sure the last estimate was. The network is "Beat This!" (small model, MIT; see
`models/README.md`); its inference runs on two compute threads that `rten` owns.
