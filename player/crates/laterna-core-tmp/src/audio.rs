//! Live audio input for the WebAudio ops: a capture stream (cpal) on a chosen device, mixed down to
//! mono into a ring buffer, and the AnalyserNode maths of Chrome's RealtimeAnalyser (Blackman window,
//! FFT magnitudes / N, time smoothing, decibels mapped to bytes).
//!
//! Device choice: `laterna <show> --audio-in "<name>[:<channels>]"` (a case-insensitive part of the device name,
//! or "default"; channels 1-based, "1" or "1,2" or "3-4"; default: all channels averaged). Without it,
//! an AudioInput op's "Audio Input" device label is used when a device has that name, else the system
//! default input. `laterna devices audio` lists the inputs.
//!
//! One stream per device for the process, on a thread of its own: every patch reads the same ring, so one that just
//! loaded (a take) has the last samples at once. It stays open. A device that fails or stops delivering (unplugged)
//! is silent, and opened again as soon as it is back.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

/// samples kept (the largest AnalyserNode fftSize)
const RING: usize = 32768;

/// What a device's callbacks write.
struct Sink {
    ring: Mutex<VecDeque<f32>>,
    /// bits of an f64 (the device may come back at another rate)
    sample_rate: AtomicU64,
    /// callbacks so far
    delivered: AtomicU64,
    failed: AtomicBool,
    /// samples so far
    samples: AtomicU64,
}

impl Sink {
    fn new() -> Arc<Sink> {
        Arc::new(Sink { ring: Mutex::new(VecDeque::with_capacity(RING)), sample_rate: AtomicU64::new(48000f64.to_bits()), delivered: AtomicU64::new(0), failed: AtomicBool::new(false), samples: AtomicU64::new(0) })
    }
    /// On the audio thread: never more than RING samples, so the ring never grows (no allocation there).
    fn push(&self, frames: impl Iterator<Item = f32>) {
        let mut r = self.ring.lock().unwrap_or_else(|e| e.into_inner());
        let mut n = 0;
        for s in frames {
            n += 1;
            if r.len() == RING {
                r.pop_front();
            }
            r.push_back(s);
        }
        self.samples.fetch_add(n, Ordering::Relaxed);
        drop(r);
        self.delivered.fetch_add(1, Ordering::Relaxed);
    }
}

pub struct AudioIn {
    /// its device's
    own: Arc<Sink>,
    /// the one it reads: its own, or the selected input's (`select`)
    reads: Mutex<Arc<Sink>>,
}

/// An open device: what keeps it running, its sample rate and what to log.
type Opened<S> = (S, f64, String);

/// How an input watches its device.
#[derive(Clone, Copy)]
struct Watch {
    /// looked at this often
    every: Duration,
    /// nothing delivered for this long: it is gone
    stall: Duration,
    /// between two tries to open it again
    retry: Duration,
}

const WATCH: Watch = Watch { every: Duration::from_millis(250), stall: Duration::from_secs(3), retry: Duration::from_secs(2) };

/// How long a patch waits for a device to open.
const OPEN_WAIT: Duration = Duration::from_secs(10);

impl AudioIn {
    /// Opens a device with `open` on a thread that keeps it (streams cannot change threads) and opens it again when
    /// it fails. An error: it did not open the first time, and the thread is gone.
    fn start<S>(label: String, watch: Watch, open: impl Fn(&Arc<Sink>) -> Result<Opened<S>, String> + Send + 'static) -> Result<Arc<AudioIn>, String> {
        let sink = Sink::new();
        let input = Arc::new(AudioIn { own: sink.clone(), reads: Mutex::new(sink.clone()) });
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("audio input".into())
            .spawn(move || {
                let mut stream = match open(&sink) {
                    Ok((s, rate, what)) => {
                        sink.sample_rate.store(rate.to_bits(), Ordering::Relaxed);
                        eprintln!("audio input: {}", what);
                        let _ = tx.send(Ok(()));
                        Some(s)
                    }
                    Err(e) => {
                        let _ = tx.send(Err(e));
                        return;
                    }
                };
                let (mut seen, mut since, mut gone) = (0, Instant::now(), false);
                loop {
                    std::thread::sleep(watch.every);
                    let n = sink.delivered.load(Ordering::Relaxed);
                    if n != seen {
                        (seen, since) = (n, Instant::now());
                        if std::mem::take(&mut gone) {
                            eprintln!("audio input \"{}\": back", label);
                        }
                    }
                    if !sink.failed.load(Ordering::Relaxed) && since.elapsed() < watch.stall {
                        continue;
                    }
                    if !std::mem::replace(&mut gone, true) {
                        eprintln!("audio input \"{}\": no sound any more; silent until it is back", label);
                    }
                    drop(stream.take());
                    sink.ring.lock().unwrap_or_else(|e| e.into_inner()).clear();
                    seen = sink.delivered.load(Ordering::Relaxed);
                    sink.failed.store(false, Ordering::Relaxed);
                    while stream.is_none() {
                        std::thread::sleep(watch.retry);
                        if let Ok((s, rate, _)) = open(&sink) {
                            sink.sample_rate.store(rate.to_bits(), Ordering::Relaxed);
                            stream = Some(s);
                        }
                    }
                    since = Instant::now();
                }
            })
            .map_err(|e| e.to_string())?;
        rx.recv_timeout(OPEN_WAIT).unwrap_or_else(|_| Err("does not open".into()))?;
        Ok(input)
    }

    fn sink(&self) -> Arc<Sink> {
        self.reads.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// The samples that came so far (for `since`).
    pub fn delivered(&self) -> u64 {
        self.sink().samples.load(Ordering::Relaxed)
    }

    /// The mono samples after the `seen`-th, oldest first (of those still held); `seen` is brought up to date.
    pub fn since(&self, seen: &mut u64) -> Vec<f32> {
        let sink = self.sink();
        let ring = sink.ring.lock().unwrap_or_else(|e| e.into_inner());
        let now = sink.samples.load(Ordering::Relaxed);
        let n = (now.saturating_sub(*seen) as usize).min(ring.len());
        *seen = now;
        ring.range(ring.len() - n..).copied().collect()
    }

    pub fn sample_rate(&self) -> f64 {
        f64::from_bits(self.sink().sample_rate.load(Ordering::Relaxed))
    }

    /// the last `n` mono samples, oldest first (zeros before the stream delivered enough). The audio thread
    /// waits for this lock, so it is held for two copies only (allocated before).
    /// At the thread's level (`set_level`).
    pub fn latest(&self, n: usize) -> Vec<f32> {
        let mut out = vec![0.0; n];
        let sink = self.sink();
        let ring = sink.ring.lock().unwrap_or_else(|e| e.into_inner());
        let (front, back) = ring.as_slices();
        newest_into(front, back, &mut out);
        drop(ring);
        let level = LEVEL.get();
        if level != 1.0 {
            out.iter_mut().for_each(|s| *s *= level);
        }
        out
    }
}

thread_local! {
    static LEVEL: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}

/// How loud this thread hears the inputs (`latest`; 1: as they are). A live patch runs on a thread of its own.
pub fn set_level(level: f32) {
    LEVEL.set(level);
}

/// The newest samples of a ring held as two slices (front, then back) into the end of `out`; what the ring lacks
/// stays as it is in `out`.
fn newest_into(front: &[f32], back: &[f32], out: &mut [f32]) {
    let n = out.len();
    let from_back = back.len().min(n);
    out[n - from_back..].copy_from_slice(&back[back.len() - from_back..]);
    let from_front = front.len().min(n - from_back);
    out[n - from_back - from_front..n - from_back].copy_from_slice(&front[front.len() - from_front..]);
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

fn open(spec: &str, sink: &Arc<Sink>) -> Result<Opened<cpal::Stream>, String> {
    let (name, channels) = parse_spec(spec)?;
    let device = find_device(&name)?;
    let config = device.default_input_config().map_err(|e| e.to_string())?;
    let n_ch = config.channels() as usize;
    if let Some(c) = channels.iter().find(|c| **c >= n_ch) {
        return Err(format!("audio input has {} channels, channel {} requested", n_ch, c + 1));
    }
    let pick: Vec<usize> = if channels.is_empty() { (0..n_ch).collect() } else { channels };
    let push = sink.clone();
    let failing = sink.clone();
    let err = move |e: cpal::StreamError| {
        // (a lost buffer is no reason to open it again)
        if matches!(e, cpal::StreamError::DeviceNotAvailable) {
            failing.failed.store(true, Ordering::Relaxed);
        } else {
            eprintln!("audio input: {}", e);
        }
    };
    let stream_config: cpal::StreamConfig = config.clone().into();
    let stream = match config.sample_format() {
        cpal::SampleFormat::F32 => {
            let pick = pick.clone();
            device.build_input_stream(&stream_config, move |data: &[f32], _| {
                push.push(data.chunks(n_ch).map(|f| pick.iter().map(|c| f[*c]).sum::<f32>() / pick.len() as f32));
            }, err, None)
        }
        cpal::SampleFormat::I16 => {
            let pick = pick.clone();
            device.build_input_stream(&stream_config, move |data: &[i16], _| {
                push.push(data.chunks(n_ch).map(|f| pick.iter().map(|c| f[*c] as f32 / 32768.0).sum::<f32>() / pick.len() as f32));
            }, err, None)
        }
        cpal::SampleFormat::I32 => {
            let pick = pick.clone();
            device.build_input_stream(&stream_config, move |data: &[i32], _| {
                push.push(data.chunks(n_ch).map(|f| pick.iter().map(|c| f[*c] as f32 / 2147483648.0).sum::<f32>() / pick.len() as f32));
            }, err, None)
        }
        f => return Err(format!("unsupported audio sample format {:?}", f)),
    }
    .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    let name = device.name().unwrap_or_default();
    let what = format!("{} ({} Hz, {} of {} channels)", name, config.sample_rate().0, pick.len(), n_ch);
    Ok((stream, config.sample_rate().0 as f64, what))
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

/// The inputs of this computer: name, channels.
pub fn devices() -> Vec<(String, u16)> {
    let Ok(all) = cpal::default_host().input_devices() else { return vec![] };
    all.filter_map(|d| Some((d.name().ok()?, d.default_input_config().ok()?.channels()))).collect()
}

/// Only the switcher opens devices; `laterna-render` (conformance, ProRes) analyses silence, like the reference
/// page, where nobody clicks the microphone's Start.
pub static LIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// --audio-in: overrides the devices named in the patch (set once at startup)
pub static SPEC: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// The inputs opened so far, by device spec: shared by all engines of the process. One that did not open is not kept
/// (the next patch that wants it tries again).
static OPENED: Mutex<Option<HashMap<String, Arc<AudioIn>>>> = Mutex::new(None);

/// The input all patches listen to, whatever device they name (`select`).
static SELECTED: Mutex<Option<String>> = Mutex::new(None);

fn opened<'a>(all: &'a mut HashMap<String, Arc<AudioIn>>, spec: &str) -> Result<&'a Arc<AudioIn>, String> {
    if !all.contains_key(spec) {
        let of = spec.to_string();
        all.insert(spec.to_string(), AudioIn::start(of.clone(), WATCH, move |sink| open(&of, sink))?);
    }
    Ok(&all[spec])
}

/// Every patch listens to this device from now on, also those that run; None: each to its own again. Returns it.
pub fn select(spec: Option<&str>) -> Result<Option<Arc<AudioIn>>, String> {
    let mut all = OPENED.lock().unwrap_or_else(|e| e.into_inner());
    let all = all.get_or_insert_with(HashMap::new);
    let to = spec.map(|s| opened(all, s).cloned()).transpose();
    let one = to.as_ref().ok().and_then(|t| t.as_ref());
    *SELECTED.lock().unwrap_or_else(|e| e.into_inner()) = one.and(spec).map(String::from);
    for a in all.values() {
        *a.reads.lock().unwrap_or_else(|e| e.into_inner()) = one.unwrap_or(a).own.clone();
    }
    to
}

/// The input for an AudioInput op whose device dropdown says `label` ("Default"/"None": the system input).
pub fn input(label: &str) -> Option<Arc<AudioIn>> {
    if !LIVE.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    let selected = SELECTED.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let forced = selected.as_ref().or(SPEC.get());
    let spec = match forced {
        Some(s) => s.clone(),
        None if label.is_empty() || label == "Default" || label == "None" => "default".into(),
        None => label.to_string(),
    };
    // held while it opens: two patches that load at once open it once
    let mut all = OPENED.lock().unwrap_or_else(|e| e.into_inner());
    let all = all.get_or_insert_with(HashMap::new);
    let mut get = |spec: &str| -> Option<Arc<AudioIn>> {
        match opened(all, spec) {
            Ok(a) => Some(a.clone()),
            Err(e) => {
                eprintln!("audio input \"{}\": {}", spec, e);
                None
            }
        }
    };
    // a device named in the patch that is not here: the default input
    get(&spec).or_else(|| (forced.is_none() && spec != "default").then(|| get("default")).flatten())
}

/// An "audioNode" port value: a source and the gain applied on the way (Gain ops, volume, mute).
pub struct AudioNode {
    pub input: Option<Arc<AudioIn>>,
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
        self.input.as_ref().map_or(48000.0, |i| i.sample_rate())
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
        let k = if first { 0.0 } else { self.smoothing.clamp(0.0, 1.0) };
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

    /// The newest samples from a wrapped ring, against a plain copy of the last n.
    #[test]
    fn newest_samples_of_a_wrapped_ring() {
        let mut ring = VecDeque::with_capacity(8);
        for k in 0..13 {
            if ring.len() == 8 {
                ring.pop_front();
            }
            ring.push_back(k as f32);
        }
        for n in [0, 1, 3, 5, 8, 11] {
            let mut out = vec![0.0; n];
            let (f, b) = ring.as_slices();
            newest_into(f, b, &mut out);
            let mut want = vec![0.0; n];
            let have = ring.len().min(n);
            for (k, s) in ring.iter().skip(ring.len() - have).enumerate() {
                want[n - have + k] = *s;
            }
            assert_eq!(out, want, "n = {}", n);
        }
    }

    /// A device that goes away: silence, then its sound again once it is back; what reads it keeps its handle.
    #[test]
    fn an_unplugged_device_comes_back() {
        static PLUGGED: AtomicBool = AtomicBool::new(true);
        /// a device that delivers its value every 2 ms while it is open and plugged in
        struct Fake(Arc<AtomicBool>);
        impl Drop for Fake {
            fn drop(&mut self) {
                self.0.store(true, Ordering::Relaxed);
            }
        }
        let opened = Arc::new(AtomicU64::new(0));
        let count = opened.clone();
        let watch = Watch { every: Duration::from_millis(5), stall: Duration::from_millis(100), retry: Duration::from_millis(10) };
        let a = AudioIn::start("fake".into(), watch, move |sink| {
            if !PLUGGED.load(Ordering::Relaxed) {
                return Err("not there".into());
            }
            let n = count.fetch_add(1, Ordering::Relaxed) + 1;
            let closed = Arc::new(AtomicBool::new(false));
            let (c, s) = (closed.clone(), sink.clone());
            std::thread::spawn(move || {
                while !c.load(Ordering::Relaxed) {
                    if PLUGGED.load(Ordering::Relaxed) {
                        s.push([n as f32; 4].into_iter());
                    }
                    std::thread::sleep(Duration::from_millis(2));
                }
            });
            Ok((Fake(closed), 44100.0 * n as f64, "fake".into()))
        })
        .unwrap();
        let until = |v: f32| {
            let t = Instant::now();
            while a.latest(1)[0] != v && t.elapsed() < Duration::from_secs(5) {
                std::thread::sleep(Duration::from_millis(2));
            }
            assert_eq!(a.latest(1), [v]);
        };
        until(1.0);
        assert_eq!(a.sample_rate(), 44100.0);
        PLUGGED.store(false, Ordering::Relaxed);
        until(0.0);
        PLUGGED.store(true, Ordering::Relaxed);
        until(2.0);
        let mut seen = a.delivered();
        std::thread::sleep(Duration::from_millis(30));
        let new = a.since(&mut seen);
        assert!(!new.is_empty() && new.len() % 4 == 0 && new.iter().all(|s| *s == 2.0), "{:?}", new);
        assert_eq!((a.sample_rate(), opened.load(Ordering::Relaxed)), (88200.0, 2));
        // one that is not there at the start
        assert!(AudioIn::start::<()>("none".into(), watch, |_| Err("no".into())).is_err());
    }

    /// The first window has its full level, the ones after it are smoothed.
    #[test]
    fn analyser_starts_at_the_level() {
        let s: Vec<f32> = (0..256).map(|i| (2.0 * std::f64::consts::PI * 16.0 * i as f64 / 256.0).sin() as f32 * 0.01).collect();
        let mut a = Analyser { fft_size: 256, smoothing: 0.9, ..Analyser::default() };
        let first = a.analyse(&s).0[16];
        assert!(first > 0);
        assert_eq!(a.analyse(&s).0[16], first);
        let quieter = a.analyse(&vec![0.0; 256]).0[16];
        assert!(quieter > 0 && quieter < first);
    }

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
