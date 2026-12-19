//! Video files for Ops.Gl.Textures.VideoTexture_v4: FFmpeg (ffmpeg-next, linked against the system's FFmpeg) decodes
//! on a thread of its own into RGBA frames; the op asks for the frame at a time on the patch clock.
//!
//! The thread decodes ahead (a few frames, a bounded channel) and, with `looping`, starts again at the end with the
//! times running on (the second pass of a 2 s clip is 2..4 s), so a looping video never waits for a seek. `frame_at`
//! blocks until the frame for its time is decoded: renders are exact, and the decoder is ahead while playing.
//! YUV is converted with the stream's matrix and range (BT.709 for HD, BT.601 below 720 lines when untagged), like
//! Chrome; alpha (ProRes 4444, VP9/WebM with alpha) is kept, unpremultiplied. Audio is not played.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TryRecvError};
use std::sync::Arc;

use ffmpeg_next as ff;

/// one decoded picture: RGBA rows top first
pub struct Frame {
    /// seconds from the start of the clip; on later loop passes + n * duration
    pub time: f64,
    pub rgba: Vec<u8>,
    seek_gen: u64,
}

pub struct Video {
    pub width: usize,
    pub height: usize,
    /// seconds (the container's duration, the length of one loop pass)
    pub duration: f64,
    rx: Receiver<Result<Frame, String>>,
    /// a seek request: (generation << 32) | millis; the thread compares the generation
    seek: Arc<AtomicU64>,
    gen: u64,
    cur: Option<Frame>,
    next: Option<Frame>,
    ended: bool,
    looping: bool,
    /// added to the thread's times: after a seek into a later loop pass the thread counts from pass 0
    pass_offset: f64,
}

struct Meta {
    width: usize,
    height: usize,
    duration: f64,
}

impl Video {
    pub fn open(path: &Path, looping: bool) -> Result<Video, String> {
        let (meta_tx, meta_rx) = sync_channel::<Result<Meta, String>>(1);
        let (tx, rx) = sync_channel(3);
        let seek = Arc::new(AtomicU64::new(0));
        let (p, s) = (path.to_path_buf(), seek.clone());
        std::thread::Builder::new()
            .name("video".into())
            .spawn(move || decode_thread(p, looping, s, meta_tx, tx))
            .map_err(|e| e.to_string())?;
        let meta = laterna_base_gl::without_turn(|| meta_rx.recv()).map_err(|_| "video: decoder thread ended".to_string())??;
        Ok(Video { width: meta.width, height: meta.height, duration: meta.duration, rx, seek, gen: 0, cur: None, next: None, ended: false, pass_offset: 0.0, looping })
    }

    /// Start decoding again at `t` seconds (a frame before or at it is shown first).
    pub fn seek(&mut self, t: f64) {
        self.gen += 1;
        self.seek.store((self.gen << 32) | ((t.max(0.0) * 1000.0) as u64 & 0xffff_ffff), Ordering::SeqCst);
        self.cur = None;
        self.next = None;
        self.ended = false;
    }

    fn recv(&mut self) -> Option<Frame> {
        loop {
            // a frame that is not there yet: the others render while this waits
            let got = match self.rx.try_recv() {
                Err(TryRecvError::Empty) => laterna_base_gl::without_turn(|| self.rx.recv()).map_err(|_| TryRecvError::Disconnected),
                r => r,
            };
            match got {
                Ok(Ok(mut f)) if f.seek_gen == self.gen => {
                    f.time += self.pass_offset;
                    return Some(f);
                }
                Ok(Ok(_)) => continue, // decoded before the last seek
                Ok(Err(_)) | Err(_) => {
                    self.ended = true;
                    return None;
                }
            }
        }
    }

    /// The frame showing at `t` (seconds, unwrapped: past `duration` while looping), or None before any frame.
    /// A time before the current frame, or more than 2 s ahead, seeks.
    pub fn frame_at(&mut self, t: f64) -> Option<&Frame> {
        let behind = self.cur.as_ref().is_some_and(|c| t + 1e-6 < c.time);
        let far = self.cur.as_ref().is_some_and(|c| t > c.time + 2.0) && self.duration > 0.0;
        if behind || far {
            let pass = if self.looping && self.duration > 0.0 { (t / self.duration).floor() } else { 0.0 };
            self.seek(t - pass * self.duration);
            // the thread restarts its times at the seek point's pass 0
            self.pass_offset = pass * self.duration;
        }
        if self.cur.is_none() && !self.ended {
            self.cur = self.recv();
        }
        loop {
            if self.next.is_none() && !self.ended {
                self.next = self.recv();
            }
            match &self.next {
                Some(n) if n.time <= t + 1e-6 => self.cur = self.next.take(),
                _ => break,
            }
        }
        self.cur.as_ref()
    }

    /// no frames after the current one (end of a clip that does not loop, or an error)
    pub fn at_end(&self) -> bool {
        self.ended && self.next.is_none()
    }
}

fn decode_thread(path: PathBuf, looping: bool, seek: Arc<AtomicU64>, meta_tx: SyncSender<Result<Meta, String>>, tx: SyncSender<Result<Frame, String>>) {
    let opened = (|| -> Result<_, String> {
        ff::init().map_err(|e| e.to_string())?;
        let ictx = ff::format::input(&path).map_err(|e| format!("{}: {}", path.display(), e))?;
        let st = ictx.streams().best(ff::media::Type::Video).ok_or(format!("{}: no video stream", path.display()))?;
        let index = st.index();
        let tb = f64::from(st.time_base());
        let start = if st.start_time() == ff::ffi::AV_NOPTS_VALUE { 0 } else { st.start_time() };
        let ctx = ff::codec::context::Context::from_parameters(st.parameters()).map_err(|e| e.to_string())?;
        let dec = ctx.decoder().video().map_err(|e| e.to_string())?;
        let duration = if ictx.duration() > 0 { ictx.duration() as f64 / f64::from(ff::ffi::AV_TIME_BASE) } else { st.duration() as f64 * tb };
        Ok((ictx, index, tb, start, dec, duration))
    })();
    let (mut ictx, index, tb, start, mut dec, duration) = match opened {
        Ok(o) => o,
        Err(e) => {
            let _ = meta_tx.send(Err(e));
            return;
        }
    };
    let (w, h) = (dec.width() as usize, dec.height() as usize);
    if meta_tx.send(Ok(Meta { width: w, height: h, duration })).is_err() {
        return;
    }
    let mut scaler: Option<(ff::format::Pixel, ff::software::scaling::Context)> = None;
    let mut gen = 0u64;
    let mut pass = 0.0f64;
    let mut skip_before = f64::NEG_INFINITY; // after a seek: drop frames before the target (keeping the one at it)
    let mut held: Option<Frame> = None; // the last frame before the seek target
    loop {
        // a new seek?
        let s = seek.load(Ordering::SeqCst);
        if s >> 32 != gen {
            gen = s >> 32;
            let t = (s & 0xffff_ffff) as f64 / 1000.0;
            let _ = ictx.seek((t * f64::from(ff::ffi::AV_TIME_BASE)) as i64, ..(t * f64::from(ff::ffi::AV_TIME_BASE)) as i64 + 1);
            dec.flush();
            pass = 0.0;
            skip_before = t;
            held = None;
        }
        let mut got_packet = false;
        let mut eof = true;
        for (st, packet) in ictx.packets() {
            eof = false;
            if st.index() != index {
                continue;
            }
            got_packet = true;
            let _ = dec.send_packet(&packet);
            break;
        }
        if eof {
            let _ = dec.send_eof();
        }
        let mut frame = ff::frame::Video::empty();
        while dec.receive_frame(&mut frame).is_ok() {
            let pts = frame.timestamp().or(frame.pts()).unwrap_or(0);
            let time = (pts - start) as f64 * tb;
            let rgba = match convert(&mut scaler, &frame, w, h) {
                Ok(d) => d,
                Err(e) => {
                    let _ = tx.send(Err(e));
                    return;
                }
            };
            let f = Frame { time: time + pass, rgba, seek_gen: gen };
            if time + 1e-6 < skip_before {
                held = Some(f);
                continue;
            }
            if let Some(h) = held.take() {
                if time > skip_before + 1e-6 && tx.send(Ok(h)).is_err() {
                    return;
                }
            }
            skip_before = f64::NEG_INFINITY;
            if tx.send(Ok(f)).is_err() {
                return; // the op is gone
            }
            if seek.load(Ordering::SeqCst) >> 32 != gen {
                break;
            }
        }
        if eof && !got_packet {
            if let Some(h) = held.take() {
                let _ = tx.send(Ok(h));
            }
            if !looping || duration <= 0.0 {
                let _ = tx.send(Err("end".into()));
                // wait for a seek (or the op going away)
                while seek.load(Ordering::SeqCst) >> 32 == gen {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                    if Arc::strong_count(&seek) == 1 {
                        return;
                    }
                }
                continue;
            }
            pass += duration;
            let _ = ictx.seek(0, ..1);
            dec.flush();
        }
    }
}

/// a decoded frame as RGBA8 rows (top first), with the stream's YUV matrix and range
fn convert(scaler: &mut Option<(ff::format::Pixel, ff::software::scaling::Context)>, frame: &ff::frame::Video, w: usize, h: usize) -> Result<Vec<u8>, String> {
    let fmt = frame.format();
    if scaler.as_ref().map(|s| s.0) != Some(fmt) {
        let mut ctx = ff::software::scaling::Context::get(fmt, w as u32, h as u32, ff::format::Pixel::RGBA, w as u32, h as u32, ff::software::scaling::Flags::BILINEAR | ff::software::scaling::Flags::ACCURATE_RND | ff::software::scaling::Flags::FULL_CHR_H_INT)
            .map_err(|e| e.to_string())?;
        use ff::color::{Range, Space};
        let cs = match frame.color_space() {
            Space::BT709 => ff::ffi::SWS_CS_ITU709,
            Space::BT2020NCL | Space::BT2020CL => ff::ffi::SWS_CS_BT2020,
            Space::SMPTE240M => ff::ffi::SWS_CS_SMPTE240M,
            Space::BT470BG | Space::SMPTE170M | Space::FCC => ff::ffi::SWS_CS_ITU601,
            _ if h >= 720 => ff::ffi::SWS_CS_ITU709,
            _ => ff::ffi::SWS_CS_ITU601,
        };
        let full = frame.color_range() == Range::JPEG || matches!(fmt, ff::format::Pixel::YUVJ420P | ff::format::Pixel::YUVJ422P | ff::format::Pixel::YUVJ444P);
        unsafe {
            let coefs = ff::ffi::sws_getCoefficients(cs as i32);
            let dst = ff::ffi::sws_getCoefficients(ff::ffi::SWS_CS_DEFAULT as i32);
            ff::ffi::sws_setColorspaceDetails(ctx.as_mut_ptr(), coefs, full as i32, dst, 1, 0, 1 << 16, 1 << 16);
        }
        *scaler = Some((fmt, ctx));
    }
    let mut out = ff::frame::Video::empty();
    scaler.as_mut().unwrap().1.run(frame, &mut out).map_err(|e| e.to_string())?;
    let stride = out.stride(0);
    let data = out.data(0);
    let row = w * 4;
    let mut rgba = vec![0u8; row * h];
    for y in 0..h {
        rgba[y * row..(y + 1) * row].copy_from_slice(&data[y * stride..y * stride + row]);
    }
    Ok(rgba)
}
