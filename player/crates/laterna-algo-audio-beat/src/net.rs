//! The small "Beat This!" network (models/README.md): for every 20 ms of sound, how likely a beat and a bar's first beat
//! is (fit.rs lays an even grid over that). About 0.1 to 0.2 s of work for 12 s of sound.

use std::sync::Arc;

use rten::{Model, NodeId, RunOptions, ThreadPool, Value};
use rten_tensor::AsView;
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Async, FixedAsync, Resampler, SincInterpolationParameters, SincInterpolationType, WindowFunction};

use crate::fit::fit;
use crate::Estimate;

/// what the network was trained on
const RATE: f64 = 22050.0;
/// its frames a second
pub(crate) const FPS: f64 = 50.0;
const MELS: usize = 128;
/// silence around the sound, as in its training (frames)
const BORDER: usize = 6;

pub struct Net {
    mel: Model,
    beats: Model,
    options: RunOptions,
}

impl Net {
    pub fn new() -> Result<Net, String> {
        let load = |d: &'static [u8]| Model::load_static_slice(d).map_err(|e| format!("beat network: {}", e));
        // two threads: the rest of the CPU belongs to the patches
        let options = RunOptions::default().with_thread_pool(Some(Arc::new(ThreadPool::with_num_threads(2))));
        let mel = load(include_bytes!("../models/mel_spectrogram.onnx"))?;
        let beats = load(include_bytes!("../models/beat_this_small.onnx"))?;
        Ok(Net { mel, beats, options })
    }

    /// The tempo and the beat of `sound` (mono). None: too short, silent, or no beat in it. `known`: the tempo so far, which
    /// stays unless another fits better.
    pub fn estimate(&self, sound: &[f32], rate: f64, known: Option<f64>) -> Option<Estimate> {
        if (sound.len() as f64) < 4.0 * rate || sound.iter().all(|s| s.abs() < 0.001) {
            return None;
        }
        match self.likely(sound, rate) {
            Ok((beats, ones)) => fit(&beats, &ones, known),
            Err(e) => {
                eprintln!("beat network: {}", e);
                None
            }
        }
    }

    /// Per frame, how likely a beat and a bar's first beat is (0..1).
    fn likely(&self, sound: &[f32], rate: f64) -> Result<(Vec<f32>, Vec<f32>), String> {
        // (as loud as the recordings it knows, whatever the input's level)
        let top = sound.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        let sound: Vec<f32> = resample(sound, rate)?.into_iter().map(|s| s * 0.8 / top).collect();
        let mel = run(&self.mel, &self.options, "audio_pcm", &[1, sound.len()], sound, &["mel_spectrogram"])?.remove(0);
        let frames = mel.len() / MELS;
        let mut framed = vec![0.0; (frames + 2 * BORDER) * MELS];
        framed[BORDER * MELS..(BORDER + frames) * MELS].copy_from_slice(&mel);
        let shape = [1, frames + 2 * BORDER, MELS];
        let mut logits = run(&self.beats, &self.options, "spectrogram", &shape, framed, &["beat", "downbeat"])?.into_iter();
        // the network gives logits; the sigmoid makes them chances
        let mut chance = || {
            let frame_logits = logits.next().unwrap_or_default();
            frame_logits.iter().skip(BORDER).take(frames).map(|l| 1.0 / (1.0 + (-l).exp())).collect::<Vec<f32>>()
        };
        Ok((chance(), chance()))
    }
}

/// Runs a model on one input and returns the outputs named, as numbers.
fn run(m: &Model, options: &RunOptions, input: &str, shape: &[usize], data: Vec<f32>, outputs: &[&str]) -> Result<Vec<Vec<f32>>, String> {
    let id = |n: &str| m.node_id(n).map_err(|e| e.to_string());
    let value = Value::from_shape(shape, data).map_err(|e| format!("{:?}", e))?;
    let ids: Vec<NodeId> = outputs.iter().map(|n| id(n)).collect::<Result<_, _>>()?;
    let out = m.run(vec![(id(input)?, (&value).into())], &ids, Some(options.clone())).map_err(|e| e.to_string())?;
    out.into_iter().map(|v| v.into_tensor::<f32>().map(|t| t.to_vec()).ok_or_else(|| "no numbers".to_string())).collect()
}

/// `sound` at `rate` to the network's rate.
fn resample(sound: &[f32], rate: f64) -> Result<Vec<f32>, String> {
    let params = SincInterpolationParameters {
        sinc_len: 128,
        f_cutoff: 0.95,
        interpolation: SincInterpolationType::Linear,
        oversampling_factor: 128,
        window: WindowFunction::BlackmanHarris2,
    };
    let mut resampler = Async::<f32>::new_sinc(RATE / rate, 1.1, &params, sound.len(), 1, FixedAsync::Input).map_err(|e| e.to_string())?;
    let input = InterleavedSlice::new(sound, 1, sound.len()).map_err(|e| format!("{:?}", e))?;
    Ok(resampler.process(&input, 0, None).map_err(|e| e.to_string())?.take_data())
}
