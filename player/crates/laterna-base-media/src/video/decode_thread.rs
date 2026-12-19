//! The decoder thread: decodes ahead into a bounded channel, follows seeks (dropping the frames before the target
//! but the one showing at it), and with `looping` starts again at the end with the times running on (the second
//! pass of a 2 s clip is 2..4 s), so a looping video never waits for a seek.

use std::path::PathBuf;
use std::sync::mpsc::SyncSender;
use std::sync::Arc;
use std::time::Duration;

use ffmpeg_next as ff;

use super::decoder::{open, Opened};
use super::picture::{self, Scaler};
use super::reader::{Decode, Frame};
use super::seek::SeekRequest;

/// What the reader learns once the file is open.
pub(super) struct Meta {
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) duration: f64,
}

/// Where the thread is: which seek it serves, which loop pass, and the frame held back after a seek.
struct Position {
    seek_generation: u64,
    /// added to the stream's times: n * duration on the n-th loop pass
    pass: f64,
    /// after a seek: drop frames before the target (keeping the one at it)
    skip_before: f64,
    /// the last frame before the seek target
    held: Option<Frame>,
}

/// Whether the thread goes on: Stop when the reader is gone or a picture could not be made (sent as an error).
enum Sent {
    GoOn,
    Stop,
}

pub(super) fn decode_thread(
    path: PathBuf, looping: bool, decode: Decode, seek: Arc<SeekRequest>, meta_tx: SyncSender<Result<Meta, String>>,
    frames: SyncSender<Result<Frame, String>>,
) {
    let mut opened = match open(&path, decode) {
        Ok(opened) => opened,
        Err(e) => {
            let _ = meta_tx.send(Err(e));
            return;
        }
    };
    let decoder = &opened.decoder.decoder;
    let meta = Meta { width: decoder.width() as usize, height: decoder.height() as usize, duration: opened.duration };
    if meta_tx.send(Ok(meta)).is_err() {
        return;
    }
    let mut scaler = Scaler::default();
    let mut position = Position { seek_generation: 0, pass: 0.0, skip_before: f64::NEG_INFINITY, held: None };
    loop {
        let (generation, target) = seek.get();
        if generation != position.seek_generation {
            let timestamp = (target * f64::from(ff::ffi::AV_TIME_BASE)) as i64;
            let _ = opened.input.seek(timestamp, ..timestamp + 1);
            opened.decoder.decoder.flush();
            position = Position { seek_generation: generation, pass: 0.0, skip_before: target, held: None };
        }
        let (got_packet, eof) = send_next_packet(&mut opened);
        if let Sent::Stop = send_decoded(&mut opened, &mut scaler, &mut position, &seek, &frames) {
            return;
        }
        if eof && !got_packet {
            if let Some(held) = position.held.take() {
                let _ = frames.send(Ok(held));
            }
            if !looping || opened.duration <= 0.0 {
                let _ = frames.send(Err("end".into()));
                // wait for a seek (or the reader going away)
                while seek.generation() == position.seek_generation {
                    std::thread::sleep(Duration::from_millis(5));
                    if Arc::strong_count(&seek) == 1 {
                        return;
                    }
                }
                continue;
            }
            position.pass += opened.duration;
            let _ = opened.input.seek(0, ..1);
            opened.decoder.decoder.flush();
        }
    }
}

/// Hands the decoder the next packet of the video stream, or the end of the file. (got a packet, at the end)
fn send_next_packet(opened: &mut Opened) -> (bool, bool) {
    let mut got_packet = false;
    let mut eof = true;
    for (stream, packet) in opened.input.packets() {
        eof = false;
        if stream.index() != opened.stream {
            continue;
        }
        got_packet = true;
        let _ = opened.decoder.decoder.send_packet(&packet);
        break;
    }
    if eof {
        let _ = opened.decoder.decoder.send_eof();
    }
    (got_packet, eof)
}

/// Sends every frame the decoder has ready, until a new seek comes.
fn send_decoded(
    opened: &mut Opened, scaler: &mut Scaler, position: &mut Position, seek: &SeekRequest,
    frames: &SyncSender<Result<Frame, String>>,
) -> Sent {
    loop {
        let mut decoded = ff::frame::Video::empty();
        if opened.decoder.decoder.receive_frame(&mut decoded).is_err() {
            return Sent::GoOn;
        }
        let pts = decoded.timestamp().or(decoded.pts()).unwrap_or(0);
        let time = (pts - opened.start) as f64 * opened.time_base;
        let made = match &mut opened.decoder.hw {
            Some(hw) => hw.picture(decoded, scaler),
            None => picture::from_frame(decoded, scaler, false),
        };
        let picture = match made {
            Ok(picture) => picture,
            Err(e) => {
                let _ = frames.send(Err(e));
                return Sent::Stop;
            }
        };
        let frame = Frame { time: time + position.pass, picture, seek_generation: position.seek_generation };
        if time + 1e-6 < position.skip_before {
            position.held = Some(frame);
            continue;
        }
        if let Some(held) = position.held.take() {
            if time > position.skip_before + 1e-6 && frames.send(Ok(held)).is_err() {
                return Sent::Stop;
            }
        }
        position.skip_before = f64::NEG_INFINITY;
        if frames.send(Ok(frame)).is_err() {
            return Sent::Stop;
        }
        if seek.generation() != position.seek_generation {
            return Sent::GoOn;
        }
    }
}
