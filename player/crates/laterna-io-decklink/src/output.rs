//! `DeckLinkOutput`: one output of a card as laterna-core's `Output`.

use std::sync::Arc;
use std::time::Duration;

use laterna_base_gl::pack::Format;
use laterna_base_gl::{GLuint, OffscreenGlContext};
use laterna_core::ports::{Output, OutputError};
use laterna_core::FrameRate;
use parking_lot::Mutex;

use crate::ffi::{CardOutput, OpenRequest, Refusal, SendError};
use crate::packing::CardPacker;
use crate::sender::{Back, Frame, Sender};
use crate::spec::{Kind, Spec};

/// Frames the card holds before playback starts.
const PREROLL: i32 = 3;

pub struct DeckLinkOutput {
    card: CardOutput,
    /// the spec it was opened with, for messages
    name: String,
    key_only: bool,
    width: i32,
    height: i32,
    rate: Option<FrameRate>,
    packer: CardPacker,
    grouped: bool,
    sender: Arc<Sender>,
    back: Arc<Mutex<Back>>,
}

// the SDK's output calls are thread-safe, and the packer's GL objects are gone (`close`) before an output moves to
// the thread that closes the card (`retire`)
unsafe impl Send for DeckLinkOutput {}

/// The message for a frame the card did not take: what it was asked, and the SDK's answer.
pub(crate) fn refused(name: &str, why: Refusal, card: CardOutput) -> String {
    let what = match why {
        Refusal::NotTaken => "it did not take a frame",
        Refusal::NotStarted => "it did not start playing",
        Refusal::NoMemory => "no memory for a frame",
    };
    format!("--decklink {}: {} (error {:08x})", name, what, card.last_result())
}

impl DeckLinkOutput {
    /// Opens the output described by a `--decklink` value.
    pub fn open(spec: &str) -> Result<DeckLinkOutput, String> {
        Self::open_retrying(spec, 0, false, Arc::new(Sender::new(1)))
    }

    /// Opens several outputs; without a keyer they share a playback group and start on the same frame (devices
    /// of one card; others start one after another).
    pub fn open_all(specs: &[&str]) -> Result<Vec<DeckLinkOutput>, String> {
        // a card that failed may still be closing: that would switch off the output opened here
        laterna_core::ports::join_retired();
        let group = if specs.len() > 1 { 1 } else { 0 };
        let sender = Arc::new(Sender::new(specs.len()));
        let mut outs = vec![];
        for (i, spec) in specs.iter().enumerate() {
            let out = Self::open_retrying(spec, group, i == 0, sender.clone())?;
            if group > 0 && !out.grouped && !Spec::parse(spec).uses_keyer() {
                eprintln!("warning: --decklink {}: no synchronized start on this device; outputs may be a frame apart", spec);
            }
            outs.push(out);
        }
        Ok(outs)
    }

    /// Right after another player stopped (Ctrl+C), the driver may hold the output for a moment: tries for 2 s.
    fn open_retrying(spec: &str, group: i32, leader: bool, sender: Arc<Sender>) -> Result<DeckLinkOutput, String> {
        let mut tries = 0;
        loop {
            match Self::open_once(spec, group, leader, sender.clone()) {
                Err(e) if e.contains("in use") && tries < 10 => {
                    tries += 1;
                    std::thread::sleep(Duration::from_millis(200));
                }
                result => return result,
            }
        }
    }

    fn open_once(spec: &str, group: i32, leader: bool, sender: Arc<Sender>) -> Result<DeckLinkOutput, String> {
        let parsed = Spec::parse(spec);
        let request = OpenRequest {
            device: parsed.device,
            mode: parsed.mode,
            keying: parsed.keying(),
            psf: parsed.psf,
            preroll: PREROLL,
            group,
            leader,
        };
        let opened = CardOutput::open(&request).map_err(|e| format!("--decklink {}: {}", spec, e))?;
        let format = match opened.output.yuv_format() {
            Some(rec601) => Format::Yuv422 { rec601 },
            None => Format::Bgra,
        };
        let key_only = parsed.kind == Kind::Key;
        let known_rate = opened.duration > 0 && opened.scale > 0;
        Ok(DeckLinkOutput {
            card: opened.output,
            name: spec.to_string(),
            key_only,
            width: opened.width,
            height: opened.height,
            rate: known_rate.then(|| FrameRate::new(opened.scale as u32, opened.duration as u32)),
            packer: CardPacker::new(opened.width, opened.height, format, key_only),
            grouped: opened.grouped,
            sender,
            back: Arc::default(),
        })
    }

    /// Frame size of the mode.
    pub fn size_cpu(&self) -> (i32, i32) {
        (self.width, self.height)
    }

    pub fn fps_cpu(&self) -> f64 {
        self.rate.map_or(0.0, FrameRate::fps)
    }

    /// Schedules a CPU frame (BGRA, top row first); blocks while the card's queue is full.
    pub fn send_cpu(&mut self, bgra: &[u8], stride: usize) -> Result<(), String> {
        self.card.send_bgra(bgra, stride, self.key_only).map_err(|e| {
            let why = match e {
                SendError::Refused(why) => why,
                SendError::Stopped => Refusal::NoMemory,
            };
            refused(&self.name, why, self.card)
        })
    }
}

impl Output for DeckLinkOutput {
    fn present(&mut self, ctx: &OffscreenGlContext, src: GLuint, _index: u64) -> Result<(), OutputError> {
        if ctx.width != self.width || ctx.height != self.height {
            return Err(OutputError::GiveUp(format!(
                "--decklink {}: the patch renders {}x{}, the mode is {}x{} (leave out --width/--height)",
                self.name, ctx.width, ctx.height, self.width, self.height
            )));
        }
        if let Some(e) = self.back.lock().err.take() {
            return Err(OutputError::Retry(e));
        }
        let packed = self.packer.pack(&ctx.gl, src, &self.back).map_err(OutputError::Reopen)?;
        if let Some((buf, stride)) = packed {
            let frame = Frame { card: self.card, name: self.name.clone(), buf, stride, back: self.back.clone() };
            self.sender.send(frame);
        }
        Ok(())
    }

    fn close(&mut self, ctx: &OffscreenGlContext) {
        self.packer.delete(&ctx.gl);
    }

    fn retire(self: Box<Self>) {
        laterna_core::ports::retire_on_thread(self);
    }

    fn frame_rate(&self) -> Option<FrameRate> {
        self.rate
    }

    fn size(&self) -> Option<(i32, i32)> {
        Some((self.width, self.height))
    }
}

impl Drop for DeckLinkOutput {
    fn drop(&mut self) {
        // the frames still queued for this card go out first
        self.sender.flush();
        let (done, late, dropped) = self.card.stats();
        self.card.close();
        eprintln!("decklink {}: {} frames out, {} late, {} dropped", self.name, done, late, dropped);
    }
}
