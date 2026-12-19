//! Video files: FFmpeg (ffmpeg-next, linked against the system's FFmpeg) decodes on a thread of its own; the caller
//! asks for the frame at a time on its own clock and draws its picture into a texture (`gl::Drawer`).
//!
//! The thread decodes ahead (a few frames, a bounded channel) and, with `looping`, starts again at the end with the
//! times running on (the second pass of a 2 s clip is 2..4 s), so a looping video never waits for a seek. `frame_at`
//! blocks until the frame for its time is decoded: renders are exact, and the decoder is ahead while playing.
//! A picture is the decoder's planes (YUV, alpha when the clip has it); the shader converts them with the stream's matrix and range
//! (BT.709 for HD, BT.601 below 720 lines when untagged), like Chrome. `Decode::Hardware` decodes on the GPU
//! (VideoToolbox, VAAPI) where the platform has the codec, and falls back to software. Audio is not played.

pub mod colour;
pub mod gl;
mod hw;
pub mod picture;

pub use gl::{Drawer, Drawn};
pub use hw::GpuPicture;
pub use picture::Picture;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TryRecvError};
use std::sync::Arc;

use ffmpeg_next as ff;

/// Where frames are decoded
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decode {
    /// on the CPU: the same frames everywhere (renders)
    Software,
    /// on the GPU's decoder where it has the codec, else on the CPU. `keep_on_gpu`: the frames stay in its memory
    /// (`Picture::Gpu`, for a `Drawer` that can bind them, `Drawer::zero_copy`), else they are copied to memory.
    Hardware { keep_on_gpu: bool },
}

/// one decoded picture
pub struct Frame {
    /// seconds from the start of the clip; on later loop passes + n * duration
    pub time: f64,
    pub picture: Picture,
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
    pub fn open(path: &Path, looping: bool, decode: Decode) -> Result<Video, String> {
        let (meta_tx, meta_rx) = sync_channel::<Result<Meta, String>>(1);
        let (tx, rx) = sync_channel(3);
        let seek = Arc::new(AtomicU64::new(0));
        let (p, s) = (path.to_path_buf(), seek.clone());
        std::thread::Builder::new()
            .name("video".into())
            .spawn(move || decode_thread(p, looping, decode, s, meta_tx, tx))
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

/// the decoder, and the hardware it uses (dropped after it)
struct Decoder {
    dec: ff::decoder::Video,
    hw: Option<hw::Hardware>,
}

fn decode_thread(path: PathBuf, looping: bool, decode: Decode, seek: Arc<AtomicU64>, meta_tx: SyncSender<Result<Meta, String>>, tx: SyncSender<Result<Frame, String>>) {
    let opened = (|| -> Result<_, String> {
        ff::init().map_err(|e| e.to_string())?;
        let ictx = ff::format::input(&path).map_err(|e| format!("{}: {}", path.display(), e))?;
        let st = ictx.streams().best(ff::media::Type::Video).ok_or(format!("{}: no video stream", path.display()))?;
        let index = st.index();
        let tb = f64::from(st.time_base());
        let start = if st.start_time() == ff::ffi::AV_NOPTS_VALUE { 0 } else { st.start_time() };
        let mut ctx = ff::codec::context::Context::from_parameters(st.parameters()).map_err(|e| e.to_string())?;
        let alpha = has_alpha(&st);
        let hw = match decode {
            Decode::Software => None,
            Decode::Hardware { keep_on_gpu } => unsafe { hw::Hardware::attach(ctx.as_mut_ptr(), alpha, keep_on_gpu) },
        };
        // VP9 alpha is a second stream beside the picture: only libvpx decodes it
        let libvpx = (alpha && ctx.id() == ff::codec::Id::VP9).then(|| ff::decoder::find_by_name("libvpx-vp9")).flatten();
        let dec = match libvpx {
            Some(codec) => ctx.decoder().open_as(codec).and_then(|o| o.video()),
            None => ctx.decoder().video(),
        };
        let dec = Decoder { dec: dec.map_err(|e| e.to_string())?, hw };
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
    let (w, h) = (dec.dec.width() as usize, dec.dec.height() as usize);
    if meta_tx.send(Ok(Meta { width: w, height: h, duration })).is_err() {
        return;
    }
    let mut scaler = picture::Scaler::default();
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
            dec.dec.flush();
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
            let _ = dec.dec.send_packet(&packet);
            break;
        }
        if eof {
            let _ = dec.dec.send_eof();
        }
        loop {
            let mut frame = ff::frame::Video::empty();
            if dec.dec.receive_frame(&mut frame).is_err() {
                break;
            }
            let pts = frame.timestamp().or(frame.pts()).unwrap_or(0);
            let time = (pts - start) as f64 * tb;
            let made = match &mut dec.hw {
                Some(hw) => hw.picture(frame, &mut scaler),
                None => picture::from_frame(frame, &mut scaler, false),
            };
            let picture = match made {
                Ok(p) => p,
                Err(e) => {
                    let _ = tx.send(Err(e));
                    return;
                }
            };
            let f = Frame { time: time + pass, picture, seek_gen: gen };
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
            dec.dec.flush();
        }
    }
}

/// The stream has alpha: a pixel format with it (ProRes 4444), or WebM's alpha_mode (VP9 alpha)
fn has_alpha(st: &ff::format::stream::Stream) -> bool {
    let format = unsafe { (*st.parameters().as_ptr()).format };
    let desc = unsafe { ff::ffi::av_pix_fmt_desc_get(std::mem::transmute::<i32, ff::ffi::AVPixelFormat>(format)).as_ref() };
    desc.is_some_and(|d| d.flags & ff::ffi::AV_PIX_FMT_FLAG_ALPHA as u64 != 0) || st.metadata().get("alpha_mode") == Some("1")
}

#[cfg(test)]
mod tests {
    use super::*;
    use picture::Kind;

    fn asset(path: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..").join(path)
    }

    /// VP9 with alpha (WebM's alpha_mode): libvpx decodes the alpha stream too
    #[test]
    fn vp9_alpha_is_kept() {
        let mut v = Video::open(&asset("player/crates/laterna-base-media/tests/alpha.webm"), false, Decode::Hardware { keep_on_gpu: false }).unwrap();
        let Picture::Memory(m) = &v.frame_at(0.0).unwrap().picture else { panic!("on the GPU") };
        assert_eq!((m.layout.kind, m.layout.alpha), (Kind::Planar, true));
    }

    #[test]
    fn software_frames_are_planes_and_loop_on() {
        let mut v = Video::open(&asset("conformance/cases/assets/still.webm"), true, Decode::Software).unwrap();
        assert_eq!((v.width, v.height), (320, 240));
        let f = v.frame_at(0.0).unwrap();
        assert_eq!(f.time, 0.0);
        let Picture::Memory(m) = &f.picture else { panic!("a software frame on the GPU") };
        assert_eq!((m.layout.kind, m.layout.alpha, m.layout.colour), (Kind::Planar, false, colour::Colour { matrix: colour::Matrix::Bt709, full_range: false }));
        // the second pass runs on in time
        let t = v.frame_at(v.duration + 0.5).unwrap().time;
        assert!(t > v.duration && t <= v.duration + 0.5, "{t}");
        // back in time: a seek
        assert!(v.frame_at(0.1).unwrap().time <= 0.1);
    }

    /// The GPU's decoder where the platform has one (VideoToolbox on a Mac): frames copied to memory, or kept on it and
    /// described as planes the shader reads. Where it fails to start (a sandbox without IOSurfaces), software decodes.
    #[test]
    #[cfg(target_os = "macos")]
    fn hardware_frames_or_software_after_all() {
        let clip = asset("shows/neoscon/30-key-video-drop/DROP.mov");
        let mut v = Video::open(&clip, false, Decode::Hardware { keep_on_gpu: false }).unwrap();
        let f = v.frame_at(0.5).unwrap();
        let Picture::Memory(m) = &f.picture else { panic!("kept on the GPU") };
        if !f.picture.decoded_on_gpu() {
            assert_eq!(m.layout.kind, Kind::Planar);
            eprintln!("no hardware decoding here: software decoded");
            return;
        }
        assert_eq!(m.layout.kind, Kind::SemiPlanar);
        let mut v = Video::open(&clip, false, Decode::Hardware { keep_on_gpu: true }).unwrap();
        let Picture::Gpu(g) = &v.frame_at(0.5).unwrap().picture else { panic!("not kept on the GPU") };
        let (_, layout) = g.surface().expect("an NV12 IOSurface");
        assert_eq!((layout.kind, layout.bytes, layout.colour.matrix), (Kind::SemiPlanar, 1, colour::Matrix::Bt601));
        let Picture::Memory(m) = g.download().unwrap() else { panic!() };
        assert_eq!((m.width, m.height), (256, 256));
    }
}
