//! `DeckLinkOutput`: one output of a card as laterna-core's `Output`.

use std::sync::{Arc, Weak};
use std::time::Duration;

use laterna_base_gl::pack::Format;
use laterna_base_gl::{without_turn, FixedSize, OffscreenGlContext, Picture};
use laterna_core::ports::{Output, OutputError};
use laterna_core::show::routing::decklink_spec::{DeckLinkSignal, DeckLinkSpec};
use laterna_core::FrameRate;

use crate::ffi::{CardFrames, CardOutput, OpenError, OpenRequest, Refusal, SendError};
use crate::packing::CardPacker;

pub struct DeckLinkOutput {
    card: Arc<CardOutput>,
    /// the spec it was opened with, for messages
    name: String,
    key_only: bool,
    width: i32,
    height: i32,
    rate: Option<FrameRate>,
    /// pictures of another size than the mode's, scaled
    fixed_size: FixedSize,
    packer: CardPacker,
    grouped: bool,
    /// the group's last output: after it, all of them wait for room (one that failed may be gone)
    waits_for: Vec<Weak<CardOutput>>,
}

// the packer's GL objects are gone (`close`) before an output moves to
// the thread that closes the card (`retire`)
unsafe impl Send for DeckLinkOutput {}

/// The message for a frame the card did not take: what it was asked, and the SDK's answer.
fn refused(name: &str, why: Refusal, card: &CardOutput) -> String {
    let what = match why {
        Refusal::NotTaken => "it did not take a frame",
        Refusal::NotStarted => "it did not start playing",
        Refusal::NoMemory => "no memory for a frame",
    };
    format!("--decklink {}: {} (error {:08x})", name, what, card.last_result())
}

/// The shim's keying number: 0 none (a playback group keeps fill and key together), 1 external keyer, 2 internal keyer.
fn keying(signal: DeckLinkSignal) -> i32 {
    match signal {
        DeckLinkSignal::FillKey => 1,
        DeckLinkSignal::Internal => 2,
        DeckLinkSignal::Fill | DeckLinkSignal::Key => 0,
    }
}

impl DeckLinkOutput {
    /// Opens the output `spec` names.
    pub fn open(spec: &DeckLinkSpec) -> Result<DeckLinkOutput, String> {
        let mut output = Self::open_retrying(spec, CardFrames::default(), 0, false)?;
        output.waits_for = vec![Arc::downgrade(&output.card)];
        Ok(output)
    }

    /// Opens several outputs; without a keyer they share a playback group and start on the same frame (devices
    /// of one card; others start one after another).
    pub fn open_all(specs: &[&DeckLinkSpec], frames: CardFrames) -> Result<Vec<DeckLinkOutput>, String> {
        // a card that failed may still be closing: that would switch off the output opened here
        laterna_core::ports::join_retired();
        let group = if specs.len() > 1 { 1 } else { 0 };
        let mut outs: Vec<DeckLinkOutput> = vec![];
        for (i, spec) in specs.iter().enumerate() {
            let out = Self::open_retrying(spec, frames, group, i == 0)?;
            if group > 0 && !out.grouped && keying(spec.signal) == 0 {
                eprintln!("warning: --decklink {}: no synchronized start on this device; outputs may be a frame apart", spec);
            }
            outs.push(out);
        }
        let cards = outs.iter().map(|out| Arc::downgrade(&out.card)).collect();
        if let Some(last) = outs.last_mut() {
            last.waits_for = cards;
        }
        Ok(outs)
    }

    /// Right after another player stopped (Ctrl+C), the driver may hold the output for a moment: tries for 2 s.
    fn open_retrying(spec: &DeckLinkSpec, frames: CardFrames, group: i32, leader: bool) -> Result<DeckLinkOutput, String> {
        let mut tries = 0;
        loop {
            match Self::open_once(spec, frames, group, leader) {
                Err(e) if e.in_use && tries < 10 => {
                    tries += 1;
                    std::thread::sleep(Duration::from_millis(200));
                }
                result => return result.map_err(|e| format!("--decklink {}: {}", spec, e.text)),
            }
        }
    }

    fn open_once(spec: &DeckLinkSpec, frames: CardFrames, group: i32, leader: bool) -> Result<DeckLinkOutput, OpenError> {
        let request = OpenRequest {
            device: &spec.device.0,
            mode: &spec.mode.0,
            keying: keying(spec.signal),
            psf: spec.psf.0,
            frames,
            group,
            leader,
        };
        let opened = CardOutput::open(&request)?;
        let format = match opened.output.yuv_format() {
            Some(rec601) => Format::Yuv422 { rec601 },
            None => Format::Bgra,
        };
        let key_only = spec.signal == DeckLinkSignal::Key;
        let known_rate = opened.duration > 0 && opened.scale > 0;
        Ok(DeckLinkOutput {
            card: Arc::new(opened.output),
            name: spec.to_string(),
            key_only,
            width: opened.width,
            height: opened.height,
            rate: known_rate.then(|| FrameRate::new(opened.scale as u32, opened.duration as u32)),
            fixed_size: FixedSize::default(),
            packer: CardPacker::new(opened.width, opened.height, format, key_only),
            grouped: opened.grouped,
            waits_for: vec![],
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
        self.card.send_bgra(bgra, stride, self.key_only).map_err(|e| self.not_sent(e))
    }

    fn not_sent(&self, e: SendError) -> String {
        match e {
            SendError::Stopped => format!("--decklink {}: the card stopped taking frames", self.name),
            SendError::Refused(why) => refused(&self.name, why, &self.card),
        }
    }
}

impl Output for DeckLinkOutput {
    fn present(&mut self, ctx: &OffscreenGlContext, picture: &Picture, _index: u64) -> Result<(), OutputError> {
        let src = self.fixed_size.fbo(&ctx.gl, picture, (self.width, self.height)).map_err(OutputError::Reopen)?;
        if let Some((bytes, stride)) = self.packer.pack(&ctx.gl, src).map_err(OutputError::Reopen)? {
            let card = &self.card;
            let sent = without_turn(|| card.send_packed(bytes, stride));
            sent.map_err(|e| OutputError::Retry(self.not_sent(e)))?;
        }
        // (now, not before the next frame is sent: that one would be rendered already, and wait here getting old)
        without_turn(|| {
            for card in self.waits_for.iter().filter_map(Weak::upgrade) {
                card.wait_for_room();
            }
        });
        Ok(())
    }

    fn close(&mut self, ctx: &OffscreenGlContext) {
        self.fixed_size.delete(&ctx.gl);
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
        let (done, late, dropped) = self.card.stats();
        eprintln!("decklink {}: {} frames out, {} late, {} dropped", self.name, done, late, dropped);
    }
}
