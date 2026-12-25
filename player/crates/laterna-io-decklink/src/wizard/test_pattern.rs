//! The test pattern: an image naming each signal, sent on the outputs until stopped (simulated: written as PNGs).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::Arc;
use std::thread::JoinHandle;

use laterna_base_media::pixelfont::text;
use laterna_base_media::png::encode_rgba;
use laterna_core::show::routing::decklink_spec::DeckLinkSpec;

use crate::DeckLinkOutput;

/// One output's pattern.
pub(super) struct PatternItem {
    pub(super) spec: DeckLinkSpec,
    /// the text in the fill signal
    pub(super) fill: String,
    /// the text in the key signal, "" without the keyer
    pub(super) key: String,
}

/// The running test pattern: a thread sends it until stopped (also when dropped).
pub(super) struct Pattern {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<Result<(), String>>>,
}

impl Pattern {
    pub(super) fn stop(mut self) -> Result<(), String> {
        self.halt()
    }

    fn halt(&mut self) -> Result<(), String> {
        self.stop.store(true, Ordering::Relaxed);
        match self.thread.take() {
            Some(thread) => thread.join().map_err(|_| "test pattern thread panicked".to_string())?,
            None => Ok(()),
        }
    }
}

impl Drop for Pattern {
    fn drop(&mut self) {
        let _ = self.halt();
    }
}

/// Starts the test pattern on the outputs, each opened on its own. Returns once it is on air, with the indices of
/// the items that are and notes about the others.
pub(super) fn test_pattern(
    items: Vec<PatternItem>, simulated: bool, out_dir: Option<&str>,
) -> Result<(Pattern, Vec<usize>, Vec<String>), String> {
    if simulated {
        let dir = out_dir.unwrap_or(".");
        write_pngs(&items, dir)?;
        let note = format!("(simulated: pattern written to {}/decklink-test-*.png)", dir);
        let pattern = Pattern { stop: Arc::new(AtomicBool::new(false)), thread: None };
        return Ok((pattern, (0..items.len()).collect(), vec![note]));
    }
    let stop = Arc::new(AtomicBool::new(false));
    let (opened_tx, opened_rx) = channel::<(Vec<usize>, Vec<String>)>();
    let stopped = stop.clone();
    let thread = std::thread::spawn(move || -> Result<(), String> {
        let (mut opened, mut on_air, mut failed) = (vec![], vec![], vec![]);
        for (i, item) in items.iter().enumerate() {
            match DeckLinkOutput::open(&item.spec) {
                Ok(output) => {
                    opened.push((i, output));
                    on_air.push(i);
                }
                Err(e) => failed.push(format!("skipped: {}", e)),
            }
        }
        let _ = opened_tx.send((on_air, failed));
        if opened.is_empty() {
            return Ok(());
        }
        let (width, height) = opened[0].1.size_cpu();
        let images: Vec<Vec<u8>> = items.iter().map(|item| pattern(width, height, &item.fill, &item.key)).collect();
        while !stopped.load(Ordering::Relaxed) {
            for (i, output) in opened.iter_mut() {
                output.send_cpu(&images[*i], width as usize * 4)?;
            }
        }
        Ok(())
    });
    let (on_air, failed) = opened_rx.recv().map_err(|_| "test pattern thread ended".to_string())?;
    let pattern = Pattern { stop, thread: Some(thread) };
    if on_air.is_empty() {
        return Err(format!("no output could show the test pattern: {}", failed.join("; ")));
    }
    Ok((pattern, on_air, failed))
}

/// A simulated card's pattern: `<dir>/decklink-test-<n>-fill.png` and, with a key, `-key.png`.
fn write_pngs(items: &[PatternItem], dir: &str) -> Result<(), String> {
    let (width, height) = (1920, 1080);
    for (n, item) in items.iter().enumerate() {
        let bgra = pattern(width, height, &item.fill, &item.key);
        let fill: Vec<u8> = bgra.chunks(4).flat_map(|px| [px[2], px[1], px[0], 255]).collect();
        let base = format!("{}/decklink-test-{}", dir, n);
        let png = encode_rgba(width as u32, height as u32, &fill);
        std::fs::write(format!("{}-fill.png", base), png).map_err(|e| e.to_string())?;
        if !item.key.is_empty() {
            let key: Vec<u8> = bgra.chunks(4).flat_map(|px| [px[3], px[3], px[3], 255]).collect();
            let png = encode_rgba(width as u32, height as u32, &key);
            std::fs::write(format!("{}-key.png", base), png).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// BGRA, top row first, premultiplied: an orange box with `fill` on the left (opaque), `key` on the right as opaque
/// black text: invisible in the fill signal, white in the key signal. Transparent elsewhere.
pub fn pattern(w: i32, h: i32, fill: &str, key: &str) -> Vec<u8> {
    let (w, h) = (w as usize, h as usize);
    let mut px = vec![0u8; w * h * 4];
    let rect = |px: &mut Vec<u8>, x0: usize, y0: usize, x1: usize, y1: usize, c: [u8; 4]| {
        for y in y0..y1.min(h) {
            for x in x0..x1.min(w) {
                px[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&c);
            }
        }
    };
    if !fill.is_empty() {
        rect(&mut px, w * 4 / 100, h * 30 / 100, w * 48 / 100, h * 70 / 100, [0, 140, 255, 255]);
        text(&mut px, w, fill, w * 6 / 100, h * 30 / 100, w * 40 / 100, h * 40 / 100, [255, 255, 255, 255]);
    }
    if !key.is_empty() {
        text(&mut px, w, key, w * 52 / 100, h * 30 / 100, w * 44 / 100, h * 40 / 100, [0, 0, 0, 255]);
    }
    px
}
