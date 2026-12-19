//! Live audio input: a capture stream (cpal) on a chosen device, mixed down to mono into a ring buffer.
//!
//! Device choice: a spec "<name>[:<channels>]" (a case-insensitive part of the device name, or "default"; channels
//! 1-based, "1" or "1,2" or "3-4"; default: all channels averaged), for the whole process in `SPEC` or from now on with
//! `select`. Without one, the label a reader asks `input` for is used when a device has that name, else the system
//! default input. `devices` lists the inputs.
//!
//! One stream per device for the process, on a thread of its own: every reader reads the same ring, so one that starts
//! late has the last samples at once. It stays open. A device that fails or stops delivering (unplugged)
//! is silent, and opened again as soon as it is back.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use parking_lot::Mutex;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

/// samples kept (the largest AnalyserNode fftSize)
const RING: usize = 32768;

/// samples the audio thread can write before they are taken into the history (the watch takes them every 250 ms;
/// 680 ms at 192 kHz)
const INCOMING: usize = 4 * RING;

/// A device's samples: written by its stream (`Writer`), read by every reader.
struct Sink {
    history: Mutex<History>,
    /// bits of an f64 (the device may come back at another rate)
    sample_rate: AtomicU64,
    /// callbacks so far
    calls: AtomicU64,
    failed: AtomicBool,
}

/// The last RING samples, and the open stream's that are not in it yet.
struct History {
    ring: VecDeque<f32>,
    incoming: Option<rtrb::Consumer<f32>>,
    /// samples so far
    samples: u64,
}

impl History {
    /// Takes in what the stream wrote since.
    fn catch_up(&mut self) {
        let Some(incoming) = &mut self.incoming else { return };
        let Ok(chunk) = incoming.read_chunk(incoming.slots()) else { return };
        self.samples += chunk.len() as u64;
        for s in chunk {
            if self.ring.len() == RING {
                self.ring.pop_front();
            }
            self.ring.push_back(s);
        }
    }

    /// The stream is gone: silence until the next one writes (the count of samples goes on).
    fn forget(&mut self) {
        self.ring.clear();
        self.incoming = None;
    }
}

impl Sink {
    fn new() -> Arc<Sink> {
        let history = History { ring: VecDeque::with_capacity(RING), incoming: None, samples: 0 };
        Arc::new(Sink { history: Mutex::new(history), sample_rate: AtomicU64::new(48000f64.to_bits()), calls: AtomicU64::new(0), failed: AtomicBool::new(false) })
    }

    /// The end for a new stream; what the last one wrote and nobody took is dropped.
    fn writer(self: &Arc<Sink>) -> Writer {
        let (to, from) = rtrb::RingBuffer::new(INCOMING);
        self.history.lock().incoming = Some(from);
        Writer { to, sink: self.clone() }
    }

    /// The history, up to date.
    fn read<R>(&self, f: impl FnOnce(&History) -> R) -> R {
        let mut h = self.history.lock();
        h.catch_up();
        f(&h)
    }
}

/// What a stream's callback writes with, on the audio thread: no lock and no allocation, a wait-free ring and a
/// counter. What does not fit any more (nobody took it in for a while) is dropped.
struct Writer {
    to: rtrb::Producer<f32>,
    sink: Arc<Sink>,
}

impl Writer {
    fn push(&mut self, mono: impl ExactSizeIterator<Item = f32>) {
        let n = mono.len().min(self.to.slots());
        if let Ok(chunk) = self.to.write_chunk_uninit(n) {
            chunk.fill_from_iter(mono);
        }
        self.sink.calls.fetch_add(1, Ordering::Relaxed);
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

/// How long a reader waits for a device to open.
const OPEN_WAIT: Duration = Duration::from_secs(10);

impl AudioIn {
    /// Opens a device with `open` on a thread that keeps it (streams cannot change threads) and opens it again when
    /// it fails. An error: it did not open the first time, and the thread is gone.
    fn start<S>(label: String, watch: Watch, open: impl Fn(Writer) -> Result<Opened<S>, String> + Send + 'static) -> Result<Arc<AudioIn>, String> {
        let sink = Sink::new();
        let input = Arc::new(AudioIn { own: sink.clone(), reads: Mutex::new(sink.clone()) });
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("audio input".into())
            .spawn(move || {
                let mut stream = match open(sink.writer()) {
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
                    // (also when nobody reads: the stream's ring must not fill up)
                    sink.history.lock().catch_up();
                    let n = sink.calls.load(Ordering::Relaxed);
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
                    sink.history.lock().forget();
                    seen = sink.calls.load(Ordering::Relaxed);
                    sink.failed.store(false, Ordering::Relaxed);
                    while stream.is_none() {
                        std::thread::sleep(watch.retry);
                        if let Ok((s, rate, _)) = open(sink.writer()) {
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
        self.reads.lock().clone()
    }

    /// The samples that came so far (for `since`).
    pub fn delivered(&self) -> u64 {
        self.sink().read(|h| h.samples)
    }

    /// The mono samples after the `seen`-th, oldest first (of those still held), and the position after them (for
    /// the next call).
    pub fn since(&self, seen: u64) -> (Vec<f32>, u64) {
        self.sink().read(|h| {
            let n = (h.samples.saturating_sub(seen) as usize).min(h.ring.len());
            (h.ring.range(h.ring.len() - n..).copied().collect(), h.samples)
        })
    }

    pub fn sample_rate(&self) -> f64 {
        f64::from_bits(self.sink().sample_rate.load(Ordering::Relaxed))
    }

    /// the last `n` mono samples, oldest first (zeros before the stream delivered enough).
    /// At the thread's level (`set_level`).
    pub fn latest(&self, n: usize) -> Vec<f32> {
        let mut out = vec![0.0; n];
        self.sink().read(|h| {
            let (front, back) = h.ring.as_slices();
            newest_into(front, back, &mut out);
        });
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

/// How loud this thread hears the inputs (`latest`; 1: as they are). Each reading thread sets its own.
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

fn name_of(d: &cpal::Device) -> String {
    d.description().map(|d| d.name().to_string()).unwrap_or_default()
}

fn is_default(name: &str) -> bool {
    name.is_empty() || name.eq_ignore_ascii_case("default")
}

fn find_device(name: &str) -> Result<cpal::Device, String> {
    let host = cpal::default_host();
    if is_default(name) {
        return host.default_input_device().ok_or("no default audio input device".to_string());
    }
    let wanted = name.to_lowercase();
    let devices = host.input_devices().map_err(|e| e.to_string())?;
    let mut names = vec![];
    for d in devices {
        let n = name_of(&d);
        if n.to_lowercase().contains(&wanted) {
            return Ok(d);
        }
        names.push(n);
    }
    Err(format!("no audio input matching \"{}\" (inputs: {})", name, names.join(", ")))
}

/// Opens the device `spec` names. A named one is remembered in `known` the first time and opened by its id from then
/// on, so the same device comes back even when another one also matches the name; "default" is whichever is the
/// system's input at the time.
fn open(spec: &str, known: &OnceLock<cpal::DeviceId>, mut writer: Writer) -> Result<Opened<cpal::Stream>, String> {
    let (name, channels) = parse_spec(spec)?;
    let device = match known.get() {
        Some(id) => cpal::default_host().device_by_id(id).ok_or("not there")?,
        None => find_device(&name)?,
    };
    if !is_default(&name) {
        if let Ok(id) = device.id() {
            let _ = known.set(id);
        }
    }
    let config = device.default_input_config().map_err(|e| e.to_string())?;
    let n_ch = config.channels() as usize;
    if let Some(c) = channels.iter().find(|c| **c >= n_ch) {
        return Err(format!("audio input has {} channels, channel {} requested", n_ch, c + 1));
    }
    let pick: Vec<usize> = if channels.is_empty() { (0..n_ch).collect() } else { channels };
    let failing = writer.sink.clone();
    let err = move |e: cpal::Error| {
        // gone, or the system's input changed under a "default" stream (opened again: the new one may have another
        // rate); a lost buffer is no reason to open it again
        if matches!(e.kind(), cpal::ErrorKind::DeviceNotAvailable | cpal::ErrorKind::DeviceChanged | cpal::ErrorKind::StreamInvalidated) {
            failing.failed.store(true, Ordering::Relaxed);
        } else {
            eprintln!("audio input: {}", e);
        }
    };
    let stream_config: cpal::StreamConfig = config.clone().into();
    let stream = match config.sample_format() {
        cpal::SampleFormat::F32 => {
            let pick = pick.clone();
            device.build_input_stream(stream_config.clone(), move |data: &[f32], _| {
                writer.push(data.chunks(n_ch).map(|f| pick.iter().map(|c| f[*c]).sum::<f32>() / pick.len() as f32));
            }, err, None)
        }
        cpal::SampleFormat::I16 => {
            let pick = pick.clone();
            device.build_input_stream(stream_config.clone(), move |data: &[i16], _| {
                writer.push(data.chunks(n_ch).map(|f| pick.iter().map(|c| f[*c] as f32 / 32768.0).sum::<f32>() / pick.len() as f32));
            }, err, None)
        }
        cpal::SampleFormat::I32 => {
            let pick = pick.clone();
            device.build_input_stream(stream_config.clone(), move |data: &[i32], _| {
                writer.push(data.chunks(n_ch).map(|f| pick.iter().map(|c| f[*c] as f32 / 2147483648.0).sum::<f32>() / pick.len() as f32));
            }, err, None)
        }
        f => return Err(format!("unsupported audio sample format {:?}", f)),
    }
    .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    let name = name_of(&device);
    let what = format!("{} ({} Hz, {} of {} channels)", name, config.sample_rate(), pick.len(), n_ch);
    Ok((stream, config.sample_rate() as f64, what))
}

pub fn list() -> Result<(), String> {
    let host = cpal::default_host();
    let default = host.default_input_device().map(|d| name_of(&d));
    for d in host.input_devices().map_err(|e| e.to_string())? {
        let name = name_of(&d);
        let cfg = d.default_input_config().map(|c| format!("{} channels, {} Hz", c.channels(), c.sample_rate())).unwrap_or_else(|e| e.to_string());
        println!("{}{}  ({})", name, if Some(&name) == default.as_ref() { "  [default]" } else { "" }, cfg);
    }
    Ok(())
}

/// The inputs of this computer: name, channels.
pub fn devices() -> Vec<(String, u16)> {
    let Ok(all) = cpal::default_host().input_devices() else { return vec![] };
    all.filter_map(|d| Some((d.description().ok()?.name().to_string(), d.default_input_config().ok()?.channels()))).collect()
}

/// Devices open only once this is set (a live program); until then `input` gives None and readers analyse silence,
/// so renders are repeatable.
pub static LIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A device spec for every reader, overriding the labels they ask for (set once at startup)
pub static SPEC: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// The inputs opened so far, by device spec: shared by all readers of the process. One that did not open is not kept
/// (the next reader that wants it tries again).
static OPENED: Mutex<Option<HashMap<String, Arc<AudioIn>>>> = Mutex::new(None);

/// The input every reader listens to, whatever label it asks for (`select`).
static SELECTED: Mutex<Option<String>> = Mutex::new(None);

fn opened<'a>(all: &'a mut HashMap<String, Arc<AudioIn>>, spec: &str) -> Result<&'a Arc<AudioIn>, String> {
    if !all.contains_key(spec) {
        let of = spec.to_string();
        let known = OnceLock::new();
        all.insert(spec.to_string(), AudioIn::start(of.clone(), WATCH, move |writer| open(&of, &known, writer))?);
    }
    Ok(&all[spec])
}

/// Every reader listens to this device from now on, also those already reading; None: each to its own again. Returns it.
pub fn select(spec: Option<&str>) -> Result<Option<Arc<AudioIn>>, String> {
    let mut all = OPENED.lock();
    let all = all.get_or_insert_with(HashMap::new);
    let to = spec.map(|s| opened(all, s).cloned()).transpose();
    let one = to.as_ref().ok().and_then(|t| t.as_ref());
    *SELECTED.lock() = one.and(spec).map(String::from);
    for a in all.values() {
        *a.reads.lock() = one.unwrap_or(a).own.clone();
    }
    to
}

/// The input for a device label ("Default"/"None": the system input).
pub fn input(label: &str) -> Option<Arc<AudioIn>> {
    if !LIVE.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    let selected = SELECTED.lock().clone();
    let forced = selected.as_ref().or(SPEC.get());
    let spec = match forced {
        Some(s) => s.clone(),
        None if label.is_empty() || label == "Default" || label == "None" => "default".into(),
        None => label.to_string(),
    };
    // held while it opens: two readers that ask at once open it once
    let mut all = OPENED.lock();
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
    // a label no device has: the default input
    get(&spec).or_else(|| (forced.is_none() && spec != "default").then(|| get("default")).flatten())
}

/// An audio source and the gain applied on the way (gain, volume, mute).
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

    /// What a stream writes reaches the history on the next read: the newest RING kept, every sample counted; what
    /// does not fit the stream's ring before anyone reads is dropped; a new stream starts from silence.
    #[test]
    fn written_samples_reach_the_readers() {
        let sink = Sink::new();
        let input = AudioIn { own: sink.clone(), reads: Mutex::new(sink.clone()) };
        let mut w = sink.writer();
        assert_eq!((input.delivered(), input.latest(3)), (0, vec![0.0; 3]));
        w.push([1.0, 2.0].into_iter());
        assert_eq!(input.latest(3), [0.0, 1.0, 2.0]);
        for k in 0..20 {
            w.push((0..2048).map(|i| (k * 2048 + i) as f32));
            sink.history.lock().catch_up();
        }
        let total = 2 + 20 * 2048;
        assert_eq!(input.delivered(), total);
        assert_eq!(sink.history.lock().ring.len(), RING);
        assert_eq!(input.latest(2), [(20 * 2048 - 2) as f32, (20 * 2048 - 1) as f32]);
        // nobody reads: the stream's ring fills, the rest of a callback is dropped and the callback goes on
        w.push(std::iter::repeat_n(5.0, INCOMING + 10));
        w.push([6.0].into_iter());
        assert_eq!(input.delivered(), total + INCOMING as u64);
        assert_eq!(input.latest(1), [5.0]);
        assert_eq!(sink.calls.load(Ordering::Relaxed), 23);
        // a new stream: what the last one left is not read
        w.push([7.0].into_iter());
        sink.history.lock().forget();
        let mut w = sink.writer();
        assert_eq!(input.latest(1), [0.0]);
        w.push([8.0].into_iter());
        assert_eq!(input.latest(2), [0.0, 8.0]);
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
        let a = AudioIn::start("fake".into(), watch, move |mut writer: Writer| {
            if !PLUGGED.load(Ordering::Relaxed) {
                return Err("not there".into());
            }
            let n = count.fetch_add(1, Ordering::Relaxed) + 1;
            let closed = Arc::new(AtomicBool::new(false));
            let c = closed.clone();
            std::thread::spawn(move || {
                while !c.load(Ordering::Relaxed) {
                    if PLUGGED.load(Ordering::Relaxed) {
                        writer.push([n as f32; 4].into_iter());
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
        let seen = a.delivered();
        std::thread::sleep(Duration::from_millis(30));
        let (new, now) = a.since(seen);
        assert!(!new.is_empty() && new.len() % 4 == 0 && new.iter().all(|s| *s == 2.0), "{:?}", new);
        assert_eq!(now, seen + new.len() as u64);
        assert_eq!((a.sample_rate(), opened.load(Ordering::Relaxed)), (88200.0, 2));
        // one that is not there at the start
        assert!(AudioIn::start::<()>("none".into(), watch, |_| Err("no".into())).is_err());
    }

    #[test]
    fn channel_specs() {
        assert_eq!(parse_spec("Scarlett 2i2:1-2").unwrap(), ("Scarlett 2i2".to_string(), vec![0, 1]));
        assert_eq!(parse_spec("default").unwrap(), ("default".to_string(), vec![]));
        assert_eq!(parse_spec("Dev:3,1").unwrap(), ("Dev".to_string(), vec![2, 0]));
        assert!(parse_spec("Dev:0").is_err());
    }
}
