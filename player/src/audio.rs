//! Live audio input for the WebAudio ops: a capture stream (cpal) on a chosen device, mixed down to
//! mono into a ring buffer, and the AnalyserNode maths of Chrome's RealtimeAnalyser (Blackman window,
//! FFT magnitudes / N, time smoothing, decibels mapped to bytes).
//!
//! Device choice: `play --audio-in "<name>[:<channels>]"` (a case-insensitive part of the device name,
//! or "default"; channels 1-based, "1" or "1,2" or "3-4"; default: all channels averaged). Without it,
//! an AudioInput op's "Audio Input" device label is used when a device has that name, else the system
//! default input. `cables-native audio-list` lists the inputs.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

/// samples kept (the largest AnalyserNode fftSize)
const RING: usize = 32768;

pub struct AudioIn {
    ring: Arc<Mutex<VecDeque<f32>>>,
    pub sample_rate: f64,
    pub name: String,
    _stream: cpal::Stream,
}

impl AudioIn {
    /// the last `n` mono samples, oldest first (zeros before the stream delivered enough)
    pub fn latest(&self, n: usize) -> Vec<f32> {
        let ring = self.ring.lock().unwrap();
        let mut out = vec![0.0; n];
        let have = ring.len().min(n);
        for (k, s) in ring.iter().skip(ring.len() - have).enumerate() {
            out[n - have + k] = *s;
        }
        out
    }
}

/// "name[:channels]" -> (name, 0-based channels; empty = all)
fn parse_spec(spec: &str) -> Result<(String, Vec<usize>), String> {
    let (name, ch) = match spec.rsplit_once(':') {
        Some((n, c)) if !c.is_empty() && c.chars().all(|x| x.is_ascii_digit() || x == ',' || x == '-') => (n, c),
        _ => (spec, ""),
    };
    let mut channels = vec![];
    for part in ch.split(',').filter(|p| !p.is_empty()) {
        let (a, b) = part.split_once('-').unwrap_or((part, part));
        let (a, b): (usize, usize) = (a.parse().map_err(|_| format!("bad channel: {}", part))?, b.parse().map_err(|_| format!("bad channel: {}", part))?);
        if a == 0 || b < a {
            return Err(format!("bad channel range {} (channels count from 1)", part));
        }
        channels.extend((a..=b).map(|c| c - 1));
    }
    Ok((name.trim().to_string(), channels))
}

fn find_device(name: &str) -> Result<cpal::Device, String> {
    let host = cpal::default_host();
    if name.is_empty() || name.eq_ignore_ascii_case("default") {
        return host.default_input_device().ok_or("no default audio input device".to_string());
    }
    let wanted = name.to_lowercase();
    let devices = host.input_devices().map_err(|e| e.to_string())?;
    let mut names = vec![];
    for d in devices {
        let n = d.name().unwrap_or_default();
        if n.to_lowercase().contains(&wanted) {
            return Ok(d);
        }
        names.push(n);
    }
    Err(format!("no audio input matching \"{}\" (inputs: {})", name, names.join(", ")))
}

pub fn open(spec: &str) -> Result<AudioIn, String> {
    let (name, channels) = parse_spec(spec)?;
    let device = find_device(&name)?;
    let config = device.default_input_config().map_err(|e| e.to_string())?;
    let n_ch = config.channels() as usize;
    if let Some(c) = channels.iter().find(|c| **c >= n_ch) {
        return Err(format!("audio input has {} channels, channel {} requested", n_ch, c + 1));
    }
    let pick: Vec<usize> = if channels.is_empty() { (0..n_ch).collect() } else { channels };
    let ring = Arc::new(Mutex::new(VecDeque::with_capacity(RING + 4096)));
    let sink = ring.clone();
    let push = move |frames: &mut dyn Iterator<Item = f32>| {
        let mut r = sink.lock().unwrap();
        for s in frames {
            r.push_back(s);
        }
        let extra = r.len().saturating_sub(RING);
        r.drain(..extra);
    };
    let err = |e: cpal::StreamError| eprintln!("audio input: {}", e);
    let stream_config: cpal::StreamConfig = config.clone().into();
    let stream = match config.sample_format() {
        cpal::SampleFormat::F32 => {
            let pick = pick.clone();
            let push = push.clone();
            device.build_input_stream(&stream_config, move |data: &[f32], _| {
                push(&mut data.chunks(n_ch).map(|f| pick.iter().map(|c| f[*c]).sum::<f32>() / pick.len() as f32));
            }, err, None)
        }
        cpal::SampleFormat::I16 => {
            let pick = pick.clone();
            device.build_input_stream(&stream_config, move |data: &[i16], _| {
                push(&mut data.chunks(n_ch).map(|f| pick.iter().map(|c| f[*c] as f32 / 32768.0).sum::<f32>() / pick.len() as f32));
            }, err, None)
        }
        cpal::SampleFormat::I32 => {
            let pick = pick.clone();
            device.build_input_stream(&stream_config, move |data: &[i32], _| {
                push(&mut data.chunks(n_ch).map(|f| pick.iter().map(|c| f[*c] as f32 / 2147483648.0).sum::<f32>() / pick.len() as f32));
            }, err, None)
        }
        f => return Err(format!("unsupported audio sample format {:?}", f)),
    }
    .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    let name = device.name().unwrap_or_default();
    eprintln!("audio input: {} ({} Hz, {} of {} channels)", name, config.sample_rate().0, pick.len(), n_ch);
    Ok(AudioIn { ring, sample_rate: config.sample_rate().0 as f64, name, _stream: stream })
}

pub fn list() -> Result<(), String> {
    let host = cpal::default_host();
    let default = host.default_input_device().and_then(|d| d.name().ok());
    for d in host.input_devices().map_err(|e| e.to_string())? {
        let name = d.name().unwrap_or_default();
        let cfg = d.default_input_config().map(|c| format!("{} channels, {} Hz", c.channels(), c.sample_rate().0)).unwrap_or_else(|e| e.to_string());
        println!("{}{}  ({})", name, if Some(&name) == default.as_ref() { "  [default]" } else { "" }, cfg);
    }
    Ok(())
}

/// Only `play` opens devices; `render` (conformance, ProRes) analyses silence, like the reference
/// page, where nobody clicks the microphone's Start.
pub static LIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// --audio-in: overrides the devices named in the patch (set once at startup)
pub static SPEC: std::sync::OnceLock<String> = std::sync::OnceLock::new();

thread_local! {
    /// inputs opened so far, by device spec: shared by all engines (patch reloads, mixer layers)
    static OPENED: RefCell<HashMap<String, Option<Rc<AudioIn>>>> = RefCell::new(HashMap::new());
}

/// The input for an AudioInput op whose device dropdown says `label` ("Default"/"None": the system input).
pub fn input(label: &str) -> Option<Rc<AudioIn>> {
    if !LIVE.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    let forced = SPEC.get();
    let spec = match forced {
        Some(s) => s.clone(),
        None if label.is_empty() || label == "Default" || label == "None" => "default".into(),
        None => label.to_string(),
    };
    if let Some(a) = OPENED.with(|o| o.borrow().get(&spec).cloned()) {
        return a;
    }
    let a = match open(&spec) {
        Ok(a) => Some(Rc::new(a)),
        // a device named in the patch that is not here: the default input
        Err(e) if forced.is_none() && spec != "default" => {
            eprintln!("audio input \"{}\": {}; using the default input", spec, e);
            input("Default")
        }
        Err(e) => {
            eprintln!("audio input \"{}\": {}", spec, e);
            None
        }
    };
    OPENED.with(|o| o.borrow_mut().insert(spec, a.clone()));
    a
}

/// An "audioNode" port value: a source and the gain applied on the way (Gain ops, volume, mute).
pub struct AudioNode {
    pub input: Option<Rc<AudioIn>>,
    pub gain: f64,
}

impl AudioNode {
    pub fn samples(&self, n: usize) -> Vec<f32> {
        match &self.input {
            Some(i) => i.latest(n).into_iter().map(|s| s * self.gain as f32).collect(),
            None => vec![0.0; n],
        }
    }
    pub fn sample_rate(&self) -> f64 {
        self.input.as_ref().map_or(48000.0, |i| i.sample_rate)
    }
}

/// Chrome's RealtimeAnalyser: getByteFrequencyData / getByteTimeDomainData.
pub struct Analyser {
    pub fft_size: usize,
    pub smoothing: f64,
    pub min_db: f64,
    pub max_db: f64,
    magnitudes: Vec<f64>,
    planner: rustfft::FftPlanner<f64>,
}

impl Default for Analyser {
    fn default() -> Self {
        Analyser { fft_size: 2048, smoothing: 0.8, min_db: -100.0, max_db: -30.0, magnitudes: vec![], planner: rustfft::FftPlanner::new() }
    }
}

impl Analyser {
    pub fn bin_count(&self) -> usize {
        self.fft_size / 2
    }
    /// (frequency bytes, time domain bytes) from the latest fftSize samples
    pub fn analyse(&mut self, samples: &[f32]) -> (Vec<u8>, Vec<u8>) {
        let n = self.fft_size;
        if self.magnitudes.len() != n / 2 {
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
        let k = self.smoothing.clamp(0.0, 1.0);
        let scale = 1.0 / n as f64;
        for (i, m) in self.magnitudes.iter_mut().enumerate() {
            let v = buf[i].norm() * scale;
            *m = if m.is_finite() { k * *m + (1.0 - k) * v } else { v };
        }
        let range = self.max_db - self.min_db;
        let freq = self
            .magnitudes
            .iter()
            .map(|m| {
                let db = if *m > 0.0 { 20.0 * m.log10() } else { -1000.0 };
                (255.0 / range * (db - self.min_db)).clamp(0.0, 255.0) as u8
            })
            .collect();
        let time = samples.iter().map(|s| (128.0 * (*s as f64 + 1.0)).clamp(0.0, 255.0) as u8).collect();
        (freq, time)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analyser_finds_a_sine() {
        let mut a = Analyser { fft_size: 256, smoothing: 0.0, max_db: 0.0, ..Analyser::default() };
        // bin 16 of 256: 16 periods per window
        let s: Vec<f32> = (0..256).map(|i| (2.0 * std::f64::consts::PI * 16.0 * i as f64 / 256.0).sin() as f32 * 0.5).collect();
        let (freq, time) = a.analyse(&s);
        let peak = (0..freq.len()).max_by_key(|i| freq[*i]).unwrap();
        assert_eq!(peak, 16);
        assert_eq!(freq[100], 0);
        assert_eq!(time[0], 128);
        assert_eq!(time[4], (128.0f64 * (1.0 + s[4] as f64)) as u8);
        // silence: no bins, time domain at 128
        let (f0, t0) = a.analyse(&vec![0.0; 256]);
        assert!(f0.iter().all(|v| *v == 0) && t0.iter().all(|v| *v == 128));
    }

    #[test]
    fn channel_specs() {
        assert_eq!(parse_spec("Scarlett 2i2:1-2").unwrap(), ("Scarlett 2i2".to_string(), vec![0, 1]));
        assert_eq!(parse_spec("default").unwrap(), ("default".to_string(), vec![]));
        assert_eq!(parse_spec("Dev:3,1").unwrap(), ("Dev".to_string(), vec![2, 0]));
        assert!(parse_spec("Dev:0").is_err());
    }
}
