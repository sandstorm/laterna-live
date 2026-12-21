//! The Web Audio AnalyserNode as Chrome computes it (its RealtimeAnalyser): a Blackman window over the newest
//! `fft_size` samples, FFT magnitudes / N, smoothing over time, decibels mapped to bytes
//! (getByteFrequencyData), and the samples as bytes (getByteTimeDomainData). No device, no clock.

mod follow;

pub use follow::{Follow, Follower};

/// The AnalyserNode's settings (the Web Audio names: fftSize, smoothingTimeConstant, minDecibels, maxDecibels). The
/// defaults are the browser's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnalyserSettings {
    /// how many samples go in: a power of two
    pub fft_size: usize,
    /// 0..1: how much of the last call's magnitudes stays
    pub smoothing: f64,
    /// quieter than this is byte 0
    pub min_db: f64,
    /// louder than this is byte 255
    pub max_db: f64,
}

impl Default for AnalyserSettings {
    fn default() -> Self {
        AnalyserSettings { fft_size: 2048, smoothing: 0.8, min_db: -100.0, max_db: -30.0 }
    }
}

impl AnalyserSettings {
    /// Frequency bins: fft_size / 2.
    pub fn bin_count(&self) -> usize {
        self.fft_size / 2
    }
}

/// Chrome's RealtimeAnalyser: getByteFrequencyData / getByteTimeDomainData. Keeps the last call's magnitudes.
pub struct Analyser {
    magnitudes: Vec<f64>,
    planner: rustfft::FftPlanner<f64>,
}

impl Default for Analyser {
    fn default() -> Self {
        Analyser { magnitudes: vec![], planner: rustfft::FftPlanner::new() }
    }
}

impl Analyser {
    /// (frequency bytes, time domain bytes) from the latest `s.fft_size` samples
    pub fn analyse(&mut self, s: AnalyserSettings, samples: &[f32]) -> (Vec<u8>, Vec<u8>) {
        let n = s.fft_size;
        // the first window counts in full (a browser's rises from 0): a patch that just loaded does not dip
        let first = self.magnitudes.len() != n / 2;
        if first {
            self.magnitudes = vec![0.0; n / 2];
        }
        // Blackman window (alpha 0.16)
        let mut buf: Vec<rustfft::num_complex::Complex<f64>> = samples
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let x = i as f64 / n as f64;
                let w = 0.42 - 0.5 * (2.0 * std::f64::consts::PI * x).cos() + 0.08 * (4.0 * std::f64::consts::PI * x).cos();
                rustfft::num_complex::Complex::new(*s as f64 * w, 0.0)
            })
            .collect();
        self.planner.plan_fft_forward(n).process(&mut buf);
        let k = if first { 0.0 } else { s.smoothing.clamp(0.0, 1.0) };
        let scale = 1.0 / n as f64;
        for (i, m) in self.magnitudes.iter_mut().enumerate() {
            let v = buf[i].norm() * scale;
            *m = if m.is_finite() { k * *m + (1.0 - k) * v } else { v };
        }
        let range = s.max_db - s.min_db;
        let freq = self
            .magnitudes
            .iter()
            .map(|m| {
                let db = if *m > 0.0 { 20.0 * m.log10() } else { -1000.0 };
                (255.0 / range * (db - s.min_db)).clamp(0.0, 255.0) as u8
            })
            .collect();
        let time = samples.iter().map(|s| (128.0 * (*s as f64 + 1.0)).clamp(0.0, 255.0) as u8).collect();
        (freq, time)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first window has its full level, the ones after it are smoothed.
    #[test]
    fn analyser_starts_at_the_level() {
        let s: Vec<f32> = (0..256).map(|i| (2.0 * std::f64::consts::PI * 16.0 * i as f64 / 256.0).sin() as f32 * 0.01).collect();
        let (mut a, set) = (Analyser::default(), AnalyserSettings { fft_size: 256, smoothing: 0.9, ..Default::default() });
        let first = a.analyse(set, &s).0[16];
        assert!(first > 0);
        assert_eq!(a.analyse(set, &s).0[16], first);
        let quieter = a.analyse(set, &vec![0.0; 256]).0[16];
        assert!(quieter > 0 && quieter < first);
    }

    #[test]
    fn analyser_finds_a_sine() {
        let (mut a, set) = (Analyser::default(), AnalyserSettings { fft_size: 256, smoothing: 0.0, max_db: 0.0, ..Default::default() });
        // bin 16 of 256: 16 periods per window
        let s: Vec<f32> = (0..256).map(|i| (2.0 * std::f64::consts::PI * 16.0 * i as f64 / 256.0).sin() as f32 * 0.5).collect();
        let (freq, time) = a.analyse(set, &s);
        let peak = (0..freq.len()).max_by_key(|i| freq[*i]).unwrap();
        assert_eq!(peak, 16);
        assert_eq!(freq[100], 0);
        assert_eq!(time[0], 128);
        assert_eq!(time[4], (128.0f64 * (1.0 + s[4] as f64)) as u8);
        // silence: no bins, time domain at 128
        let (f0, t0) = a.analyse(set, &vec![0.0; 256]);
        assert!(f0.iter().all(|v| *v == 0) && t0.iter().all(|v| *v == 128));
    }
}
