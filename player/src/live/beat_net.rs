//! Where the beats are in the last seconds of sound: the small "Beat This!" network (models/README.md) says for every 20 ms
//! how likely a beat and a bar's first beat is; `fit` lays an even grid over them. About 0.1 to 0.2 s of work for 12 s of sound.

use std::sync::Arc;

use rten::{Model, NodeId, RunOptions, ThreadPool, Value};
use rten_tensor::AsView;
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Async, FixedAsync, Resampler, SincInterpolationParameters, SincInterpolationType, WindowFunction};

use super::beat::Estimate;

/// what the network was trained on
const RATE: f64 = 22050.0;
/// its frames a second
const FPS: f64 = 50.0;
const MELS: usize = 128;
/// silence around the sound, as in its training (frames)
const BORDER: usize = 6;
/// a beat this far (s) from the grid is not on it
const NEAR: f64 = 0.045;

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
        Ok(Net { mel: load(include_bytes!("../../models/mel_spectrogram.onnx"))?, beats: load(include_bytes!("../../models/beat_this_small.onnx"))?, options })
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
        let mut out = run(&self.beats, &self.options, "spectrogram", &[1, frames + 2 * BORDER, MELS], framed, &["beat", "downbeat"])?.into_iter();
        let mut chance = || out.next().unwrap_or_default().iter().skip(BORDER).take(frames).map(|l| 1.0 / (1.0 + (-l).exp())).collect::<Vec<f32>>();
        Ok((chance(), chance()))
    }
}

fn run(m: &Model, options: &RunOptions, input: &str, shape: &[usize], data: Vec<f32>, outputs: &[&str]) -> Result<Vec<Vec<f32>>, String> {
    let id = |n: &str| m.node_id(n).map_err(|e| e.to_string());
    let value = Value::from_shape(shape, data).map_err(|e| format!("{:?}", e))?;
    let ids: Vec<NodeId> = outputs.iter().map(|n| id(n)).collect::<Result<_, _>>()?;
    let out = m.run(vec![(id(input)?, (&value).into())], &ids, Some(options.clone())).map_err(|e| e.to_string())?;
    out.into_iter().map(|v| v.into_tensor::<f32>().map(|t| t.to_vec()).ok_or_else(|| "no numbers".to_string())).collect()
}

fn resample(sound: &[f32], rate: f64) -> Result<Vec<f32>, String> {
    let params = SincInterpolationParameters { sinc_len: 128, f_cutoff: 0.95, interpolation: SincInterpolationType::Linear, oversampling_factor: 128, window: WindowFunction::BlackmanHarris2 };
    let mut r = Async::<f32>::new_sinc(RATE / rate, 1.1, &params, sound.len(), 1, FixedAsync::Input).map_err(|e| e.to_string())?;
    let input = InterleavedSlice::new(sound, 1, sound.len()).map_err(|e| format!("{:?}", e))?;
    Ok(r.process(&input, 0, None).map_err(|e| e.to_string())?.take_data())
}

/// The even beat that fits best: many of the likely beats on it, and few of its own places without one (so neither half nor
/// double the tempo fits as well).
fn fit(beats: &[f32], ones: &[f32], known: Option<f64>) -> Option<Estimate> {
    let n = beats.len();
    // the likely beats: where (s, between the frames), how likely
    let peaks: Vec<(f64, f64)> = (0..n)
        .filter(|&i| beats[i] > 0.2 && (i.saturating_sub(3)..(i + 4).min(n)).all(|j| beats[j] < beats[i] || j >= i && beats[j] == beats[i]))
        .map(|i| {
            let at = |j: usize| beats.get(j).copied().unwrap_or(0.0) as f64;
            let (a, b, c) = (if i > 0 { at(i - 1) } else { 0.0 }, at(i), at(i + 1));
            let bend = a - 2.0 * b + c;
            let off = if bend < -1e-9 { (0.5 * (a - c) / bend).clamp(-0.5, 0.5) } else { 0.0 };
            ((i as f64 + off) / FPS, b)
        })
        .collect();
    if peaks.len() < 5 {
        return None;
    }
    let length = n as f64 / FPS;
    let all: f64 = peaks.iter().map(|p| p.1).sum();
    let mut best = (0.0, 0.0, 0.0); // score, period, phase
    let mut bpm = 55.0;
    while bpm < 215.0 {
        let period = 60.0 / bpm;
        let places = length / period;
        // a little rather the tempo so far, else one people count along
        let liked = if known.is_some_and(|k| (bpm / k - 1.0f64).abs() < 0.03) { 1.2 } else { (-0.5 * ((bpm / 125.0f64).log2() / 1.2).powi(2)).exp() };
        for &(from, _) in &peaks {
            let on: f64 = peaks.iter().map(|&(t, w)| w * (1.0 - (off(t, from, period) / NEAR).powi(2)).max(0.0)).sum();
            let score = 2.0 * on / (all + places) * liked;
            if score > best.0 {
                best = (score, period, from);
            }
        }
        bpm *= 1.003;
    }
    let (_, mut period, mut phase) = best;
    if period == 0.0 {
        return None;
    }
    // exactly: the straight line through the beats on it
    for _ in 0..3 {
        let on: Vec<(f64, f64, f64)> = peaks.iter().filter(|p| off(p.0, phase, period).abs() < NEAR).map(|&(t, w)| (((t - phase) / period).round(), t, w)).collect();
        let w: f64 = on.iter().map(|p| p.2).sum();
        let (mk, mt) = (on.iter().map(|p| p.2 * p.0).sum::<f64>() / w, on.iter().map(|p| p.2 * p.1).sum::<f64>() / w);
        let var: f64 = on.iter().map(|p| p.2 * (p.0 - mk).powi(2)).sum();
        if on.len() < 4 || var < 1e-9 {
            return None;
        }
        period = on.iter().map(|p| p.2 * (p.0 - mk) * (p.1 - mt)).sum::<f64>() / var;
        phase = mt - mk * period;
    }
    let on: f64 = peaks.iter().filter(|p| off(p.0, phase, period).abs() < NEAR).map(|p| p.1).sum();
    let last = phase + ((length - phase) / period).floor() * period;
    // which beat of the bar of four the last one is
    let mut bar = [0.0f64; 4];
    let mut k = 0;
    while last - k as f64 * period >= 0.0 {
        let i = ((last - k as f64 * period) * FPS).round() as usize;
        bar[k % 4] += (i.saturating_sub(2)..(i + 3).min(n)).map(|j| ones[j] as f64).fold(0.0, f64::max);
        k += 1;
    }
    let first = (0..4).max_by(|a, b| bar[*a].total_cmp(&bar[*b])).unwrap();
    let sure = bar[first] > 0.6 * bar.iter().sum::<f64>() && bar[first] > 1.0;
    Some(Estimate { bpm: 60.0 / period, ago: length - last, confidence: (2.0 * on / (all + length / period)).min(1.0), in_bar: sure.then_some(first as i64) })
}

/// How far `t` is from the nearest place of the grid.
fn off(t: f64, phase: f64, period: f64) -> f64 {
    let k = (t - phase) / period;
    (k - k.round()) * period
}
