# laterna-algo-spectrum

The Web Audio `AnalyserNode` as Chrome computes it (its RealtimeAnalyser): what `getByteFrequencyData` and
`getByteTimeDomainData` give a patch for a window of samples. Used by the cables WebAudio ops
(`laterna-content-cables`) and by ISF's audioFFT input (`laterna-content-isf`), so that a patch sees the same bytes
as in the browser.

Rule of the `algo` group: no threads, files, sockets, devices, GL, global state or clock of its own; no crate of
ours. Samples in, bytes out; capturing the samples is `laterna-base-media`'s `audio`.

## What it hides

- A Blackman window (alpha 0.16) over the newest `fft_size` samples, an FFT (`rustfft`), magnitudes divided by N.
- Smoothing over time with `smoothing` (smoothingTimeConstant); the first window counts in full, so a patch that just
  loaded does not dip (a browser's would rise from 0, but there the analyser has been running).
- Decibels mapped to bytes between `min_db` and `max_db`; time-domain samples as `128 * (1 + s)`.

## Public interface

- **`Analyser`**: public fields `fft_size`, `smoothing`, `min_db`, `max_db`; `Analyser::default()` has the
  AnalyserNode defaults (2048, 0.8, -100 dB, -30 dB).
- **`analyse(&samples) -> (frequency_bytes, time_domain_bytes)`**: `samples` are the newest `fft_size`; gives
  `fft_size / 2` frequency bytes and `fft_size` time-domain bytes. The analyser keeps the smoothed magnitudes between
  calls, so call it once per frame.
- **`bin_count()`**: `fft_size / 2` (frequencyBinCount).

```rust
use laterna_algo_spectrum::Analyser;

let mut a = Analyser { fft_size: 256, smoothing: 0.0, max_db: 0.0, ..Analyser::default() };
// 16 periods per window: bin 16
let s: Vec<f32> = (0..256).map(|i| (std::f64::consts::TAU * 16.0 * i as f64 / 256.0).sin() as f32 * 0.5).collect();
let (freq, time) = a.analyse(&s);
assert_eq!((0..freq.len()).max_by_key(|i| freq[*i]), Some(16));
assert_eq!(time[0], 128);
```

The tests check against these properties; numbers taken from Chrome itself would be the next step.
