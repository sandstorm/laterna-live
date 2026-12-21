//! `Loudness`: how loud a sound file is as a whole, by EBU R 128 (crate `ebur128`).

use ebur128::{EbuR128, Mode};

use super::sound_file::SoundFile;

/// Frames measured at a time.
const CHUNK: usize = 48_000;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Loudness {
    /// integrated loudness, LUFS
    pub integrated: f64,
    /// the loudest sample, dB (0: as loud as a sample can be)
    pub peak: f64,
}

impl Loudness {
    /// Of all of `sound` (some tenths of a second for a song). None: it is silent, or shorter than what is measured at once
    /// (0.4 s).
    pub fn of(sound: &SoundFile) -> Option<Loudness> {
        let channels = sound.channels();
        let mut meter = EbuR128::new(channels as u32, sound.rate().round() as u32, Mode::I | Mode::SAMPLE_PEAK).ok()?;
        for chunk in sound.samples().chunks(CHUNK * channels) {
            meter.add_frames_f32(chunk).ok()?;
        }
        let integrated = meter.loudness_global().ok().filter(|loudness| loudness.is_finite())?;
        let peak = (0..channels as u32).filter_map(|channel| meter.sample_peak(channel).ok()).fold(0.0, f64::max);
        Some(Loudness { integrated, peak: 20.0 * peak.log10() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Five seconds of 1 kHz on both channels, `level` dB.
    fn tone(level: f64) -> SoundFile {
        let sample = |i: usize| (10f64.powf(level / 20.0) * (std::f64::consts::TAU * 1000.0 * i as f64 / 48000.0).sin()) as f32;
        SoundFile::new(48000.0, 2, (0..5 * 48000).flat_map(|i| [sample(i); 2]).collect())
    }

    /// The standard's own measure: 1 kHz at -23 dB on two channels is -23 LUFS.
    #[test]
    fn a_tone() {
        for level in [-23.0, -6.0] {
            let loudness = Loudness::of(&tone(level)).unwrap();
            assert!((loudness.integrated - level).abs() < 0.1 && (loudness.peak - level).abs() < 0.1, "{level}: {loudness:?}");
        }
    }

    #[test]
    fn silence_has_none() {
        assert_eq!(Loudness::of(&SoundFile::new(48000.0, 2, vec![0.0; 96000 * 2])), None);
        assert_eq!(Loudness::of(&SoundFile::new(48000.0, 1, vec![0.5; 100])), None);
    }
}
