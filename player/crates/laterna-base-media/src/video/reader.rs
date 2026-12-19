//! `Video`: the caller's end of a video file. It asks for the frame at a time on its own clock (`frame_at`); the
//! decoder thread (decode_thread.rs) is ahead, and a time far off or in the past seeks.

use std::path::Path;
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::sync::Arc;

use super::decode_thread::{decode_thread, Meta};
use super::seek::SeekRequest;
use super::Picture;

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
    /// the seek it was decoded after
    pub(super) seek_generation: u64,
}

pub struct Video {
    pub width: usize,
    pub height: usize,
    /// seconds (the container's duration, the length of one loop pass)
    pub duration: f64,
    frames: Receiver<Result<Frame, String>>,
    seek: Arc<SeekRequest>,
    seek_generation: u64,
    current: Option<Frame>,
    next: Option<Frame>,
    ended: bool,
    looping: bool,
    /// added to the thread's times: after a seek into a later loop pass the thread counts from pass 0
    pass_offset: f64,
}

impl Video {
    pub fn open(path: &Path, looping: bool, decode: Decode) -> Result<Video, String> {
        let (meta_tx, meta_rx) = sync_channel::<Result<Meta, String>>(1);
        let (frames_tx, frames) = sync_channel(3);
        let seek = Arc::new(SeekRequest::default());
        let (thread_path, thread_seek) = (path.to_path_buf(), seek.clone());
        std::thread::Builder::new()
            .name("video".into())
            .spawn(move || decode_thread(thread_path, looping, decode, thread_seek, meta_tx, frames_tx))
            .map_err(|e| e.to_string())?;
        let meta = laterna_base_gl::without_turn(|| meta_rx.recv());
        let meta = meta.map_err(|_| "video: decoder thread ended".to_string())??;
        Ok(Video {
            width: meta.width,
            height: meta.height,
            duration: meta.duration,
            frames,
            seek,
            seek_generation: 0,
            current: None,
            next: None,
            ended: false,
            pass_offset: 0.0,
            looping,
        })
    }

    /// Start decoding again at `t` seconds (a frame before or at it is shown first).
    pub fn seek(&mut self, t: f64) {
        self.seek_generation += 1;
        self.seek.request(self.seek_generation, t);
        self.current = None;
        self.next = None;
        self.ended = false;
    }

    /// The next frame decoded after the last seek; None at the end or on an error.
    fn receive(&mut self) -> Option<Frame> {
        loop {
            // a frame that is not there yet: the others render while this waits
            let received = match self.frames.try_recv() {
                Err(TryRecvError::Empty) => {
                    laterna_base_gl::without_turn(|| self.frames.recv()).map_err(|_| TryRecvError::Disconnected)
                }
                other => other,
            };
            match received {
                Ok(Ok(mut frame)) if frame.seek_generation == self.seek_generation => {
                    frame.time += self.pass_offset;
                    return Some(frame);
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
        let behind = self.current.as_ref().is_some_and(|c| t + 1e-6 < c.time);
        let far = self.current.as_ref().is_some_and(|c| t > c.time + 2.0) && self.duration > 0.0;
        if behind || far {
            let pass = if self.looping && self.duration > 0.0 { (t / self.duration).floor() } else { 0.0 };
            self.seek(t - pass * self.duration);
            // the thread restarts its times at the seek point's pass 0
            self.pass_offset = pass * self.duration;
        }
        if self.current.is_none() && !self.ended {
            self.current = self.receive();
        }
        loop {
            if self.next.is_none() && !self.ended {
                self.next = self.receive();
            }
            match &self.next {
                Some(next) if next.time <= t + 1e-6 => self.current = self.next.take(),
                _ => break,
            }
        }
        self.current.as_ref()
    }

    /// no frames after the current one (end of a clip that does not loop, or an error)
    pub fn at_end(&self) -> bool {
        self.ended && self.next.is_none()
    }
}
