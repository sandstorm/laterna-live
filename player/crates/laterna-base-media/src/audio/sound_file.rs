//! `SoundFile`: a sound file decoded whole (symphonia: wav, aiff, mp3, flac, m4a, ogg), with as many channels as it has.

use std::path::Path;

use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

/// A file's samples, in memory: about 100 MB for five minutes of stereo.
pub struct SoundFile {
    rate: f64,
    channels: usize,
    /// frame after frame, `channels` samples each
    samples: Vec<f32>,
}

impl SoundFile {
    /// From samples: frame after frame, `channels` each.
    pub fn new(rate: f64, channels: usize, samples: Vec<f32>) -> SoundFile {
        SoundFile { rate, channels: channels.max(1), samples }
    }

    /// Reads and decodes all of `path` (a second or two for a song). A part that does not decode is silent.
    pub fn read(path: &Path) -> Result<SoundFile, String> {
        let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
        let mut hint = Hint::new();
        if let Some(extension) = path.extension().and_then(|extension| extension.to_str()) {
            hint.with_extension(extension);
        }
        let stream = MediaSourceStream::new(Box::new(file), Default::default());
        let format = symphonia::default::get_probe()
            .probe(&hint, stream, FormatOptions::default(), MetadataOptions::default())
            .map_err(|e| format!("no sound file: {}", e))?;
        decode(format)
    }

    pub fn rate(&self) -> f64 {
        self.rate
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    pub fn frames(&self) -> usize {
        self.samples.len() / self.channels
    }

    pub fn seconds(&self) -> f64 {
        self.frames() as f64 / self.rate
    }

    /// Frame after frame, `channels` samples each.
    pub fn samples(&self) -> &[f32] {
        &self.samples
    }

    /// The mean of the channels.
    pub fn mono(&self) -> Vec<f32> {
        self.samples.chunks_exact(self.channels).map(|frame| frame.iter().sum::<f32>() / self.channels as f32).collect()
    }

    /// Its loudest sample in every `1 / per_second` seconds, on any channel: 0..255.
    pub fn peaks(&self, per_second: u32) -> Vec<u8> {
        let count = (self.seconds() * per_second as f64).ceil() as usize;
        // (each border worked out from the start: no rounding adds up)
        let border = |k: usize| ((k as f64 * self.rate / per_second as f64).round() as usize).min(self.frames()) * self.channels;
        let loudest = |k: usize| self.samples[border(k)..border(k + 1)].iter().fold(0.0f32, |loudest, sample| loudest.max(sample.abs()));
        (0..count).map(|k| (loudest(k).min(1.0) * 255.0).round() as u8).collect()
    }
}

fn decode(mut format: Box<dyn FormatReader + '_>) -> Result<SoundFile, String> {
    let track = format.default_track(TrackType::Audio).ok_or("no sound in it")?;
    let track_id = track.id;
    let params = track.codec_params.as_ref().and_then(|params| params.audio()).ok_or("no sound in it")?;
    let mut decoder = symphonia::default::get_codecs().make_audio_decoder(params, &AudioDecoderOptions::default()).map_err(|e| e.to_string())?;
    let (mut rate, mut channels, mut samples) = (0, 0, vec![]);
    // the last packet's samples: as long is the silence for one that does not decode
    let mut packet_samples: Vec<f32> = vec![];
    while let Some(packet) = next_packet(format.as_mut())? {
        if packet.track_id != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(decoded) => {
                let (its_rate, its_channels) = (decoded.spec().rate(), decoded.spec().channels().count());
                if channels == 0 {
                    (rate, channels) = (its_rate, its_channels);
                }
                if (rate, channels) != (its_rate, its_channels) {
                    return Err("its sample rate or channels change on the way".into());
                }
                decoded.copy_to_vec_interleaved(&mut packet_samples);
            }
            Err(Error::DecodeError(_)) => packet_samples.fill(0.0),
            Err(e) => return Err(e.to_string()),
        }
        samples.extend_from_slice(&packet_samples);
    }
    if samples.is_empty() || rate == 0 {
        return Err("no sound in it".into());
    }
    Ok(SoundFile::new(rate as f64, channels, samples))
}

/// None: the end. (A file that was cut off ends where it was cut.)
fn next_packet(format: &mut (dyn FormatReader + '_)) -> Result<Option<symphonia::core::packet::Packet>, String> {
    match format.next_packet() {
        Ok(packet) => Ok(packet),
        Err(Error::ResetRequired) => Ok(None),
        Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn testdata(name: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/audio/testdata").join(name)
    }

    /// A 16-bit wav.
    fn wav(rate: u32, channels: u16, samples: &[f32]) -> Vec<u8> {
        let data: Vec<u8> = samples.iter().flat_map(|sample| ((sample * 32767.0) as i16).to_le_bytes()).collect();
        let mut wav = b"RIFF".to_vec();
        wav.extend((36 + data.len() as u32).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(channels.to_le_bytes());
        wav.extend(rate.to_le_bytes());
        wav.extend((rate * channels as u32 * 2).to_le_bytes());
        wav.extend((channels * 2).to_le_bytes());
        wav.extend(16u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend((data.len() as u32).to_le_bytes());
        wav.extend(data);
        wav
    }

    /// Half a second of 44.1 kHz stereo: silent, from 0.25 s on a tone of 440 Hz, on the right half as loud.
    #[test]
    fn compressed_files() {
        for name in ["tone.mp3", "tone.flac", "tone.m4a"] {
            let file = SoundFile::read(&testdata(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!((file.rate(), file.channels()), (44100.0, 2), "{name}");
            assert!((0.49..0.6).contains(&file.seconds()), "{name}: {}", file.seconds());
            // (from 0.35 to 0.45 s: a tone's mean square is half its height's)
            let loud = |channel: usize| (file.samples()[2 * 15435..2 * 19845].chunks_exact(2).map(|frame| frame[channel].powi(2)).sum::<f32>() / 4410.0 * 2.0).sqrt();
            assert!((loud(0) - 0.8).abs() < 0.04 && (loud(1) - 0.4).abs() < 0.03, "{name}: {} {}", loud(0), loud(1));
            let begins = file.samples().iter().position(|sample| sample.abs() > 0.1).unwrap() as f64 / 88200.0;
            assert!((0.24..0.3).contains(&begins), "{name}: begins at {begins}");
        }
    }

    #[test]
    fn three_channels() {
        let folder = std::env::temp_dir().join(format!("laterna-sound-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("click.wav");
        let samples: Vec<f32> = (0..4800).flat_map(|i| [0.5, 0.25, if i < 960 { 1.0 } else { 0.0 }]).collect();
        std::fs::write(&path, wav(48000, 3, &samples)).unwrap();
        let file = SoundFile::read(&path).unwrap();
        assert_eq!((file.rate(), file.channels(), file.frames(), file.seconds()), (48000.0, 3, 4800, 0.1));
        assert!((file.samples()[1] - 0.25).abs() < 0.001 && file.samples()[2] > 0.99);
        assert_eq!(file.peaks(50), [255, 127, 127, 127, 127], "20 ms each");
        assert!((file.mono()[0] - 1.75 / 3.0).abs() < 0.001);
        std::fs::write(&path, "no sound").unwrap();
        assert!(SoundFile::read(&path).is_err());
        assert!(SoundFile::read(&folder.join("none.wav")).is_err());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
