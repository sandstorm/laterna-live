# laterna-algo-spectrum

**How loud each pitch is, as bytes, the way Chrome's Web Audio `AnalyserNode` computes them.**

This is a pure (side-effect-free) algorithm: it does not open the sound card and has no clock. You hand it samples;
it hands back bytes. Patches written for the browser see the same bytes here.

## Sound and spectrum, briefly

A sound card delivers sound as **samples**: numbers between -1.0 and 1.0, e.g. 48,000 per second (see
`laterna-algo-beat`'s README for more). A **spectrum** says how much of each pitch (frequency) is in a stretch of
those samples: low bins are bass, high bins are treble. An FFT computes it.

```
samples (fft_size = 2048 of them, the newest)          spectrum: fft_size / 2 = 1024 bins, one byte each

   0.5 ┤ ▄▆▅     ▄▆▅     ▄▆▅                     255 ┤ █
   0.0 ┼█───▀▃──█───▀▃──█───▀▃─  ──── FFT ────►        │ █ ▃
  -0.5 ┤      ▀▇     ▀▇     ▀▇                     0 ┼─█─█▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁► bin
                                                       bin k ≈ k × 48000 / 2048 Hz (about 23 Hz apart)
```

In Rust the input is a `&[f32]` of exactly `fft_size` samples:

```rust
// 2048 samples of a quiet 440 Hz tone at 48 kHz (in reality the newest samples of an audio input)
let rate = 48000.0;
let samples: Vec<f32> = (0..2048).map(|i| (i as f32 / rate * 440.0 * std::f32::consts::TAU).sin() * 0.01).collect();
```

In Laterna Live the samples come from `laterna-base-media`'s audio input (`AudioIn::latest(n)`, the newest `n`), once
per frame. Two places analyse them: the cables WebAudio ops (`laterna-content-cables`, `ops/web_audio.rs`) and ISF's
`audioFFT` input (`laterna-content-isf`).

## Core Idea

```
 newest fft_size samples ──► Analyser::analyse ──► Blackman window ──► FFT ──► smoothed with the last call ──► dB
   &[f32], once a frame                                                         (smoothing)        │
                                                                                                    ▼
                          (frequency bytes, time-domain bytes) ◄── mapped to 0..255 between min_db and max_db
                           fft_size / 2       fft_size
```

The `Analyser` keeps the last call's magnitudes, so call it once per frame, as the browser does.

## Input

The settings are public fields (cables' and the Web Audio names in brackets). The defaults are the browser's.

```rust
use laterna_algo_spectrum::Analyser;

let mut analyser = Analyser::default();
analyser.fft_size = 2048; // (fftSize) how many samples go in: a power of two; more = finer pitches, slower to react
analyser.smoothing = 0.8; // (smoothingTimeConstant) 0 = this frame only, 0.9 = very smooth
analyser.min_db = -100.0; // (minDecibels) quieter than this is byte 0
analyser.max_db = -30.0;  // (maxDecibels) louder than this is byte 255
```

## Output

```rust
let (freq, time) = analyser.analyse(&samples); // samples.len() must be fft_size
assert_eq!(freq.len(), analyser.bin_count()); // 1024 bins: getByteFrequencyData
let peak = (0..freq.len()).max_by_key(|i| freq[*i]).unwrap();
println!("loudest near {:.0} Hz", peak as f32 * rate / analyser.fft_size as f32); // 445: the bin nearest 440
assert_eq!(time.len(), 2048);                 // the samples as bytes, 128 = silence: getByteTimeDomainData
```

The first call counts in full: a patch that just loaded does not start from silence (in a browser the analyser has
been running).

## Example: a bass level for a visual, once per frame

```rust
use laterna_algo_spectrum::Analyser;

let mut analyser = Analyser::default();
analyser.fft_size = 1024;
for _frame in 0..3 {
    // the newest 1024 samples (here: silence; in the switcher AudioIn::latest(1024))
    let newest = vec![0.0f32; analyser.fft_size];
    let (freq, _) = analyser.analyse(&newest);
    // at 48 kHz a bin is 47 Hz wide: bins 1..4 are about 47–190 Hz, the bass
    let bass = freq[1..4].iter().map(|b| *b as f32).sum::<f32>() / (3.0 * 255.0);
    println!("bass {bass:.2}"); // 0..1: scale a shape with it
}
```

The FFT is `rustfft`. The tests check properties (peaks, smoothing), not numbers taken from Chrome.
