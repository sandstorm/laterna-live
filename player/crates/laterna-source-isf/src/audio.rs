//! audio / audioFFT inputs: images one row high, the waveform (samples around 0.5) and the spectrum (0..1, Chrome's
//! AnalyserNode maths), from the machine's audio input at the level it is heard.

use laterna_algo_audio_spectrum::AnalyserSettings;
use laterna_base_gl as gl;

use crate::doc::Kind;
use crate::Isf;

impl Isf {
    /// Samples at the level they are heard.
    fn heard(&self, samples: Vec<f32>) -> Vec<f32> {
        samples.into_iter().map(|s| s * self.level).collect()
    }

    /// The audio images: the waveform (samples around 0.5) and the spectrum (0..1), in all four channels.
    pub(crate) fn update_audio(&mut self) {
        let audio_inputs = self.doc.inputs.iter().filter(|i| matches!(i.kind, Kind::Audio | Kind::AudioFft));
        let inputs: Vec<(String, Kind)> = audio_inputs.map(|i| (i.name.clone(), i.kind)).collect();
        for (name, kind) in inputs {
            let Some(t) = self.images.get(&name) else { continue };
            let n = t.w as usize;
            let bytes: Vec<u8> = match kind {
                Kind::Audio => {
                    let s = self.audio.as_ref().map_or(vec![0.0; n], |a| self.heard(a.latest(n)));
                    s.iter().map(|v| ((v.clamp(-1.0, 1.0) * 0.5 + 0.5) * 255.0) as u8).collect()
                }
                _ => {
                    let set = AnalyserSettings { fft_size: (n * 2).next_power_of_two(), ..Default::default() };
                    let s = self.audio.as_ref().map_or(vec![0.0; set.fft_size], |a| self.heard(a.latest(set.fft_size)));
                    let (freq, _) = self.analyser.analyse(set, &s);
                    let mut freq: Vec<u8> = freq.into_iter().take(n).collect();
                    if let Some(follow) = self.sound_follow {
                        let follow = laterna_algo_audio_spectrum::Follow { attack: follow.attack, release: follow.release };
                        self.followers.entry(name.clone()).or_default().follow(&mut freq, self.now, follow);
                    }
                    freq
                }
            };
            let rgba: Vec<u8> = bytes.iter().flat_map(|b| [*b, *b, *b, 255]).collect();
            unsafe {
                (self.g.BindTexture)(gl::TEXTURE_2D, t.tex);
                (self.g.TexImage2D)(gl::TEXTURE_2D, 0, gl::RGBA8 as i32, t.w, 1, 0, gl::RGBA, gl::UNSIGNED_BYTE, rgba.as_ptr() as *const _);
            }
        }
    }
}
