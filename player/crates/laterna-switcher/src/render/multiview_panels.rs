//! The multiview's drawn parts: pixel text, an ME's brightness bar, the controller's faders, the beat line.

use std::time::Instant;

use laterna_core::api::command::FaderView;
use laterna_core::api::snapshot::BeatView;

use crate::frames::TILE_W;
use super::multiview::{BEAT_H, BRIGHT_W, Rect, STRIPE};

/// What is active or marked: no colour of its own (red is on air, green comes next, yellow warns), as in the Web UI.
pub(super) const LIGHT: [f32; 3] = [0.93, 0.93, 0.93];

/// Text in a 5×7 pixel font of rects (scale: pixel size), on a box; `top` is the top edge (GL y up).
pub(super) fn pixel_text(rect: Rect, text: &str, x: i32, top: i32, scale: i32, bg: [f32; 3], fg: [f32; 3]) {
    let pad = 2 * scale;
    let n = text.chars().count() as i32;
    rect(x, top - 7 * scale - 2 * pad, n * 6 * scale - scale + 2 * pad, 7 * scale + 2 * pad, bg);
    for (k, c) in text.chars().enumerate() {
        let rows: [u8; 7] = match c {
            'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
            'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
            'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
            'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
            'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
            'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
            'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
            'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
            'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
            '-' => [0, 0, 0, 0b11111, 0, 0, 0],
            '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
            '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
            '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
            '3' => [0b01110, 0b10001, 0b00001, 0b00110, 0b00001, 0b10001, 0b01110],
            '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
            '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
            '6' => [0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110],
            '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
            '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
            '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110],
            _ => [0; 7],
        };
        let gx = x + pad + k as i32 * 6 * scale;
        for (row, bits) in rows.iter().enumerate() {
            for col in 0..5 {
                if bits & (1 << (4 - col)) != 0 {
                    rect(gx + col * scale, top - pad - (row as i32 + 1) * scale, scale, scale, fg);
                }
            }
        }
    }
}

/// How bright an ME's outputs are, right of its program (the pictures here are not darkened): a bar and per cent,
/// yellow below full.
pub(super) fn bright_bar(rect: Rect, brightness: f64, fader: Option<f64>, x: i32, y: i32, h: i32) {
    rect(x, y, BRIGHT_W, h, [0.0; 3]);
    let c = if brightness < 0.995 { [0.95, 0.8, 0.1] } else { [0.45, 0.45, 0.45] };
    let (bottom, full) = (y + 24, h - 24 - 6);
    rect(x + 16, bottom, 12, full, [0.16, 0.16, 0.16]);
    let lit = (brightness * full as f64).round() as i32;
    if lit > 0 {
        rect(x + 16, bottom, 12, lit, c);
    }
    // the controller's fader, until it has the value
    if let Some(hw) = fader {
        rect(x + 8, bottom + (hw * (full - 2) as f64) as i32, 28, 2, LIGHT);
    }
    let text = format!("{:.0}", brightness * 100.0);
    // 12 px a digit and 8 around them
    let w = text.len() as i32 * 12 + 6;
    pixel_text(rect, &text, x + (BRIGHT_W - w) / 2, y + 22, 2, [0.0; 3], c);
}

/// The controller's faders 1 to 8 under the preview, where they move something: the value, and a light mark where
/// the fader is until it has the value.
pub(super) fn fader_panel(rect: Rect, faders: &[FaderView]) {
    let (w, y) = (TILE_W / 8, 16);
    for (k, f) in faders.iter().take(8).enumerate().filter(|(_, f)| !f.label.is_empty()) {
        let (x, long) = (STRIPE + k as i32 * w + 4, w - 12);
        rect(x, y, long, 4, [0.16, 0.16, 0.16]);
        let v = (f.value * long as f64) as i32;
        if v > 0 {
            rect(x, y, v, 4, if f.picked_up { [0.3, 0.5, 0.85] } else { [0.35, 0.35, 0.35] });
        }
        if let Some(hw) = f.waits() {
            rect(x + (hw * (long - 2) as f64) as i32, y - 6, 2, 16, LIGHT);
        }
    }
}

/// The tempo, the beat of the bar and the levels, in the line under the pictures (once there is any).
pub(super) fn beat_panel(rect: Rect, beat: &BeatView, mw: i32) {
    rect(0, 0, mw, BEAT_H, [0.0; 3]);
    if !beat.on {
        return;
    }
    let now = beat.beat_at(Instant::now());
    let (y, h) = (9, 18);
    let mut x = mw - 300;
    let text = if now.is_some() { format!("{:>3.0} BPM", beat.bpm) } else { "--- BPM".into() };
    pixel_text(rect, &text, x, y + h + 4, 2, [0.0; 3], [1.0, 1.0, 1.0]);
    x += 100;
    for k in 0..4 {
        let lit = now.is_some_and(|b| b.rem_euclid(4.0) as i32 == k && b.rem_euclid(1.0) < 0.6);
        let c = if lit { LIGHT } else { [0.2, 0.2, 0.2] };
        rect(x + k * 28, y, 24, h, c);
    }
    x += 4 * 28 + 10;
    for (k, l) in beat.levels.iter().take(3).enumerate() {
        let x = x + k as i32 * 24;
        rect(x, y, 20, h, [0.16, 0.16, 0.16]);
        let l = (l * h as f32) as i32;
        if l > 0 {
            rect(x, y, 20, l, [0.7, 0.7, 0.7]);
        }
    }
}
