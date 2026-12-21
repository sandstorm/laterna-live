//! Sound output: `Speakers` lists and opens sound devices (`SystemSpeakers`: cpal's), a `Speaker` is an open one. Whoever
//! plays writes a little ahead (`queued`); the stream's callback takes the samples out of a wait-free ring.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::FromSample;
use rtrb::{Consumer, Producer, RingBuffer};

use super::device::name_of;

/// An open sound device. Stays on the thread that opened it.
pub trait Speaker {
    /// Its name, channels and rate, for people.
    fn what(&self) -> String;
    /// Frames a second.
    fn rate(&self) -> f64;
    /// How many samples a frame has.
    fn channels(&self) -> usize;
    /// Seconds until a frame written now is heard: what is queued before it, and the device's own delay.
    fn ahead(&self) -> f64;
    /// Seconds of the frames written that the device has not taken yet.
    fn queued(&self) -> f64;
    /// Frame after frame; what does not fit is dropped.
    fn write(&mut self, samples: &[f32]);
    /// It is gone, or takes nothing any more.
    fn failed(&self) -> bool;
}

/// The sound devices of a computer.
pub trait Speakers: Send + Sync {
    /// Name and channels of each.
    fn list(&self) -> Vec<(String, u16)>;
    /// Opens the device `name` ("": the system's output), with `channels` channels if it has them, else with all it has.
    fn open(&self, name: &str, channels: usize) -> Result<Box<dyn Speaker>, String>;
}

/// This computer's.
pub struct SystemSpeakers;

/// What the ring holds at most, in seconds.
const RING: f64 = 0.5;
/// A device that takes nothing for this long is gone.
const STALLED: Duration = Duration::from_secs(2);

impl Speakers for SystemSpeakers {
    fn list(&self) -> Vec<(String, u16)> {
        let Ok(devices) = cpal::default_host().output_devices() else { return vec![] };
        devices.map(|device| (name_of(&device), most_channels(&device))).collect()
    }

    fn open(&self, name: &str, channels: usize) -> Result<Box<dyn Speaker>, String> {
        let device = find(name)?;
        let (config, format) = config_with(&device, channels)?;
        let speaker = match format {
            cpal::SampleFormat::F32 => Stream::open::<f32>(&device, config),
            cpal::SampleFormat::I16 => Stream::open::<i16>(&device, config),
            cpal::SampleFormat::I32 => Stream::open::<i32>(&device, config),
            format => Err(format!("unsupported sample format {:?}", format)),
        }?;
        Ok(Box::new(speaker))
    }
}

/// The output called `name`: exactly, else the first whose name contains it.
fn find(name: &str) -> Result<cpal::Device, String> {
    let host = cpal::default_host();
    if name.is_empty() {
        return host.default_output_device().ok_or("this computer has no sound output".into());
    }
    let devices: Vec<cpal::Device> = host.output_devices().map_err(|e| e.to_string())?.collect();
    let names: Vec<String> = devices.iter().map(name_of).collect();
    let at = names.iter().position(|other| other == name).or_else(|| names.iter().position(|other| other.to_lowercase().contains(&name.to_lowercase())));
    at.and_then(|at| devices.into_iter().nth(at)).ok_or_else(|| format!("the sound device \"{}\" is not there", name))
}

fn most_channels(device: &cpal::Device) -> u16 {
    let supported = device.supported_output_configs().into_iter().flatten().map(|range| range.channels()).max();
    supported.or_else(|| device.default_output_config().ok().map(|config| config.channels())).unwrap_or(0)
}

/// The device's usual config if that has `channels`; else one with the fewest channels that are enough, at the usual rate if it
/// can; else one with all there are.
fn config_with(device: &cpal::Device, channels: usize) -> Result<(cpal::StreamConfig, cpal::SampleFormat), String> {
    let usual = device.default_output_config().map_err(|e| e.to_string())?;
    let mut others: Vec<cpal::SupportedStreamConfig> = device
        .supported_output_configs()
        .into_iter()
        .flatten()
        .map(|range| {
            let rate = usual.sample_rate().clamp(range.min_sample_rate(), range.max_sample_rate());
            range.with_sample_rate(rate)
        })
        .collect();
    let rate = usual.sample_rate();
    others.sort_by_key(|config| (config.sample_rate() != rate, config.sample_format() != cpal::SampleFormat::F32));
    let enough = |config: &&cpal::SupportedStreamConfig| config.channels() as usize >= channels;
    let chosen = Some(&usual)
        .filter(enough)
        .or_else(|| others.iter().filter(enough).min_by_key(|config| config.channels()))
        .or_else(|| others.iter().rev().max_by_key(|config| config.channels()))
        .unwrap_or(&usual);
    Ok((chosen.clone().into(), chosen.sample_format()))
}

/// What the callback tells the writer.
struct Heard {
    failed: AtomicBool,
    /// times the device asked for samples
    calls: AtomicU64,
    /// nanoseconds from the callback to the ear
    delay: AtomicU64,
}

struct Stream {
    what: String,
    rate: f64,
    channels: usize,
    ring: Producer<f32>,
    heard: Arc<Heard>,
    /// the calls seen last, and when they changed
    seen: std::cell::Cell<(u64, Instant)>,
    _stream: cpal::Stream,
}

impl Stream {
    fn open<T: cpal::SizedSample + FromSample<f32> + Send + 'static>(device: &cpal::Device, config: cpal::StreamConfig) -> Result<Stream, String> {
        let (rate, channels) = (config.sample_rate as f64, config.channels as usize);
        let (ring, samples) = RingBuffer::new((RING * rate) as usize * channels);
        let heard = Arc::new(Heard { failed: AtomicBool::new(false), calls: AtomicU64::new(0), delay: AtomicU64::new(0) });
        let failing = heard.clone();
        let on_error = move |e: cpal::Error| {
            use cpal::ErrorKind::{DeviceChanged, DeviceNotAvailable, StreamInvalidated};
            if matches!(e.kind(), DeviceNotAvailable | DeviceChanged | StreamInvalidated) {
                failing.failed.store(true, Ordering::Relaxed);
            } else {
                eprintln!("sound output: {}", e);
            }
        };
        let (telling, mut samples) = (heard.clone(), samples);
        let on_data = move |data: &mut [T], info: &cpal::OutputCallbackInfo| {
            let times = info.timestamp();
            let delay = times.playback.saturating_duration_since(times.callback);
            telling.delay.store(delay.as_nanos() as u64, Ordering::Relaxed);
            telling.calls.fetch_add(1, Ordering::Relaxed);
            take(&mut samples, data, channels);
        };
        let stream = device.build_output_stream(config, on_data, on_error, None).map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        let what = format!("{} ({} channels, {} Hz)", name_of(device), channels, rate);
        Ok(Stream { what, rate, channels, ring, heard, seen: std::cell::Cell::new((0, Instant::now())), _stream: stream })
    }
}

impl Speaker for Stream {
    fn what(&self) -> String {
        self.what.clone()
    }

    fn rate(&self) -> f64 {
        self.rate
    }

    fn channels(&self) -> usize {
        self.channels
    }

    fn ahead(&self) -> f64 {
        // (a device that says nonsense: as if it had none)
        let delay = Duration::from_nanos(self.heard.delay.load(Ordering::Relaxed)).as_secs_f64();
        self.queued() + if delay < 1.0 { delay } else { 0.0 }
    }

    fn queued(&self) -> f64 {
        let queued = self.ring.buffer().capacity() - self.ring.slots();
        (queued / self.channels) as f64 / self.rate
    }

    fn write(&mut self, samples: &[f32]) {
        write(&mut self.ring, samples, self.channels);
    }

    fn failed(&self) -> bool {
        let calls = self.heard.calls.load(Ordering::Relaxed);
        if calls != self.seen.get().0 {
            self.seen.set((calls, Instant::now()));
        }
        self.heard.failed.load(Ordering::Relaxed) || self.seen.get().1.elapsed() > STALLED
    }
}

/// Whole frames of `channels` samples, as many as fit.
fn write(ring: &mut Producer<f32>, samples: &[f32], channels: usize) {
    let fit = ring.slots().min(samples.len()) / channels * channels;
    if let Ok(chunk) = ring.write_chunk_uninit(fit) {
        chunk.fill_from_iter(samples.iter().copied());
    }
}

/// The next frames for the device; silence where there are none. Waits for nothing and allocates nothing.
fn take<T: cpal::SizedSample + FromSample<f32>>(ring: &mut Consumer<f32>, data: &mut [T], channels: usize) {
    let there = ring.slots().min(data.len()) / channels * channels;
    let (now, rest) = data.split_at_mut(there);
    if let Ok(chunk) = ring.read_chunk(there) {
        for (to, sample) in now.iter_mut().zip(chunk) {
            *to = T::from_sample_(sample.clamp(-1.0, 1.0));
        }
    }
    rest.fill(T::EQUILIBRIUM);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_frames_in_and_out() {
        let (mut ring, mut samples) = RingBuffer::new(8);
        write(&mut ring, &[0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9], 3);
        let mut heard = [9.0f32; 4];
        take(&mut samples, &mut heard, 3);
        assert_eq!(heard, [0.1, 0.2, 0.3, 0.0], "never a part of a frame: channels stay in their places");
        write(&mut ring, &[0.7, 0.8, 2.0], 3);
        let mut heard = [9.0f32; 9];
        take(&mut samples, &mut heard, 3);
        assert_eq!(heard, [0.4, 0.5, 0.6, 0.7, 0.8, 1.0, 0.0, 0.0, 0.0], "silence once nothing is left");
    }

    #[test]
    fn other_sample_formats() {
        let (mut ring, mut samples) = RingBuffer::new(8);
        write(&mut ring, &[0.5, -0.5], 1);
        let mut heard = [7i16; 3];
        take(&mut samples, &mut heard, 1);
        assert_eq!(heard, [16384, -16384, 0]);
    }
}
