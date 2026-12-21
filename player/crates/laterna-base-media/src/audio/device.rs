//! The cpal side: finding an input device by name, opening its stream mixed down to mono, listing the inputs.

use std::sync::atomic::Ordering;
use std::sync::OnceLock;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use super::input::Opened;
use super::sink::Writer;
use super::spec::{is_default, parse_spec};

pub(super) fn name_of(device: &cpal::Device) -> String {
    device.description().map(|d| d.name().to_string()).unwrap_or_default()
}

/// The first input whose name contains `name` (any case), or the system's input for "default".
fn find_device(name: &str) -> Result<cpal::Device, String> {
    let host = cpal::default_host();
    if is_default(name) {
        return host.default_input_device().ok_or("no default audio input device".to_string());
    }
    let wanted = name.to_lowercase();
    let devices = host.input_devices().map_err(|e| e.to_string())?;
    let mut names = vec![];
    for device in devices {
        let device_name = name_of(&device);
        if device_name.to_lowercase().contains(&wanted) {
            return Ok(device);
        }
        names.push(device_name);
    }
    Err(format!("no audio input matching \"{}\" (inputs: {})", name, names.join(", ")))
}

/// Opens the device `spec` names. A named one is remembered in `known` the first time and opened by its id from then
/// on, so the same device comes back even when another one also matches the name; "default" is whichever is the
/// system's input at the time.
pub(super) fn open(
    spec: &str, known: &OnceLock<cpal::DeviceId>, writer: Writer,
) -> Result<Opened<cpal::Stream>, String> {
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
    let channel_count = config.channels() as usize;
    if let Some(c) = channels.iter().find(|c| **c >= channel_count) {
        return Err(format!("audio input has {} channels, channel {} requested", channel_count, c + 1));
    }
    let pick: Vec<usize> = if channels.is_empty() { (0..channel_count).collect() } else { channels };
    let stream_config: cpal::StreamConfig = config.clone().into();
    let (mixed, count) = (pick.clone(), channel_count);
    let stream = match config.sample_format() {
        cpal::SampleFormat::F32 => mono_stream(&device, stream_config, writer, mixed, count, |s: f32| s),
        cpal::SampleFormat::I16 => mono_stream(&device, stream_config, writer, mixed, count, from_i16),
        cpal::SampleFormat::I32 => mono_stream(&device, stream_config, writer, mixed, count, from_i32),
        format => return Err(format!("unsupported audio sample format {:?}", format)),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    let rate = config.sample_rate();
    let what = format!("{} ({} Hz, {} of {} channels)", name_of(&device), rate, pick.len(), channel_count);
    Ok((stream, config.sample_rate() as f64, what))
}

/// A 16-bit sample as -1.0..1.0
fn from_i16(s: i16) -> f32 {
    s as f32 / 32768.0
}

/// A 32-bit sample as -1.0..1.0
fn from_i32(s: i32) -> f32 {
    s as f32 / 2147483648.0
}

/// A stream whose callback writes the mean of the channels `pick` of each frame, as f32 by `to_f32`.
fn mono_stream<T: cpal::SizedSample + Copy + 'static>(
    device: &cpal::Device, config: cpal::StreamConfig, mut writer: Writer, pick: Vec<usize>, channel_count: usize,
    to_f32: fn(T) -> f32,
) -> Result<cpal::Stream, String> {
    let failing = writer.sink.clone();
    let on_error = move |e: cpal::Error| {
        // gone, or the system's input changed under a "default" stream (opened again: the new one may have another
        // rate); a lost buffer is no reason to open it again
        use cpal::ErrorKind::{DeviceChanged, DeviceNotAvailable, StreamInvalidated};
        if matches!(e.kind(), DeviceNotAvailable | DeviceChanged | StreamInvalidated) {
            failing.failed.store(true, Ordering::Relaxed);
        } else {
            eprintln!("audio input: {}", e);
        }
    };
    let on_data = move |data: &[T], _: &cpal::InputCallbackInfo| {
        let mean = |frame: &[T]| pick.iter().map(|c| to_f32(frame[*c])).sum::<f32>() / pick.len() as f32;
        writer.push(data.chunks(channel_count).map(mean));
    };
    device.build_input_stream(config, on_data, on_error, None).map_err(|e| e.to_string())
}

/// Prints every input, its channels and rate, the default marked.
pub fn list() -> Result<(), String> {
    let host = cpal::default_host();
    let default = host.default_input_device().map(|d| name_of(&d));
    for device in host.input_devices().map_err(|e| e.to_string())? {
        let name = name_of(&device);
        let config = device.default_input_config();
        let format = match config {
            Ok(c) => format!("{} channels, {} Hz", c.channels(), c.sample_rate()),
            Err(e) => e.to_string(),
        };
        let mark = if Some(&name) == default.as_ref() { "  [default]" } else { "" };
        println!("{}{}  ({})", name, mark, format);
    }
    Ok(())
}

/// The inputs of this computer: name, channels.
pub fn devices() -> Vec<(String, u16)> {
    let Ok(all) = cpal::default_host().input_devices() else { return vec![] };
    let describe = |device: cpal::Device| {
        let name = device.description().ok()?.name().to_string();
        Some((name, device.default_input_config().ok()?.channels()))
    };
    all.filter_map(describe).collect()
}
