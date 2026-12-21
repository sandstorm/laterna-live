# laterna-algo-audio-beat

**Tempo and bar from sound: where in the beat we are, at any time.**

Deterministic, with no effects outside itself: it does not open the sound card, read files or keep a clock. You hand it
samples and times; it hands back a beat grid.
It keeps state between calls (`&mut self`): the same calls in the same order give the same results.

## Sound, briefly

A sound card delivers sound as **samples**: numbers between -1.0 and 1.0, e.g. 48,000 per second (48 kHz), mono
(for stereo, average left and right first). They come in **blocks**, e.g. 480 samples (10 ms) at a time, a `&[f32]`
in Rust:

```rust
// What a block looks like: 10 ms of a 100 Hz tone at 48 kHz (in reality it comes from cpal, a file, …)
let rate = 48000.0;
let block: Vec<f32> = (0..480).map(|i| (i as f32 / rate * 100.0 * std::f32::consts::TAU).sin() * 0.5).collect();
```

A **beat** is the pulse you tap your foot to; four beats make a **bar**, whose first beat is "the one". The tempo is
counted in beats per minute (bpm), e.g. 120 bpm = a beat every 0.5 s.

## Core Idea

```
 samples, last 12 s, 1×/s ─► Net::estimate ──► Tempo::heard ──► tempo.grid() ──► grid.beat(t)
                             (neural net,       (trusts it or     (bpm + where       (beat position
                              0.1–0.2 s)         not; TAP, ×2)     beat 0 was)        at any time t)
```

It answers "where in the beat are we?" Slow to find, then cheap to ask: `grid.beat(t)` is plain arithmetic, so every
frame can ask it.

## Input

The **last 12 seconds** (`MEMORY`) of the samples, about once a second, and the time on your clock. The crate keeps
no sound itself.

```rust
use laterna_algo_audio_beat::{Net, Tempo, MEMORY};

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

## Output

`tempo.grid()`, a `Copy` value, once a tempo is trusted (`None` before). Ask it at any time `t`:

```rust
if let Some(grid) = tempo.grid() {
    let beat = grid.beat(t);                     // f64: 0.0, 1.0, 2.0 … are beats; 12.25 = a quarter after beat 12
    let pulse = 1.0 - beat.fract();              // 1 on the beat, falling to 0 just before the next
    let first_of_bar = beat.rem_euclid(4.0) < 1.0; // beats 0, 4, 8 … are "the one"
    println!("{:.1} bpm, beat {:.2}, pulse {:.2}, one {}", grid.bpm(), beat, pulse, first_of_bar);
}
```

```
beat(t):  0.0      1.0      2.0      3.0      4.0      5.0  …
          │ one    │        │        │        │ one    │
pulse:    █▆▄▂     █▆▄▂     █▆▄▂     █▆▄▂     █▆▄▂     █▆▄▂
```

A whole recording has one steady grid: `net.whole_song(&samples, rate)` gives `Option<SongBeat { bpm, first }>`, joined from windows all
over it (`first`: seconds to the first bar), in about 0.15 s per window, 24 at most.

`tempo.confidence()` (0..1) says how sure the last estimate was. The network is "Beat This!" (small model, MIT; see
`models/README.md`); its inference runs on two compute threads that `rten` owns.
