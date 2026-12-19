//! The test image: which output it is, its connection, what it shows, size and frame rate, over colour bars, a grey
//! ramp and a frame at the very edge (what of it is missing, the screen cuts off). A line runs across once in 2
//! seconds, with a flash and a counter (seconds:frame) at the bottom, all from the show clock: outputs in step show
//! the same at the same time. The key signal (alpha) of a card shows it too: the texts white on black, the bars in grey.

use laterna_base_media::pixelfont::{glyph, text};

use crate::clock::FrameRate;

/// The line's way across, seconds.
const SWEEP: f64 = 2.0;

/// The strip at the bottom, for what moves.
fn strip(h: i32) -> i32 {
    (h * 12 / 100).max(9)
}

/// The white rectangles of the moving part at `time` (x, y from the bottom, width, height).
pub(super) fn moving(w: i32, h: i32, time: f64, rate: FrameRate) -> Vec<(i32, i32, i32, i32)> {
    let mut rects = vec![];
    let line = (w / 200).max(2);
    rects.push((((time / SWEEP).rem_euclid(1.0) * w as f64) as i32, 0, line, h));
    let strip_h = strip(h);
    let second = time.rem_euclid(1.0);
    if second < 0.12 {
        // on each second
        rects.push((strip_h / 4, strip_h / 4, strip_h, strip_h / 2));
    }
    let label = format!("{:02}:{:02}", time.rem_euclid(60.0) as u32, (second * rate.fps() + 1e-6) as u32);
    let scale = (strip_h / 9).max(1);
    let x0 = w - (label.len() as i32 * 6 + 2) * scale;
    for (i, c) in label.chars().enumerate() {
        for (row, bits) in glyph(c).iter().enumerate() {
            for (col, _) in bits.bytes().enumerate().filter(|(_, b)| *b == b'#') {
                rects.push((x0 + (i as i32 * 6 + col as i32) * scale, (8 - row as i32) * scale, scale, scale));
            }
        }
    }
    rects
}

/// The box the texts are in: x, y, width, height.
fn text_box(w: usize, h: usize) -> (usize, usize, usize, usize) {
    (w * 14 / 100, h * 10 / 100, w * 72 / 100, h * 58 / 100)
}

/// The still part, rows from the bottom up as GL has them. `opaque`: else the alpha is made to be seen as a key.
pub(super) fn picture(w: usize, h: usize, lines: &[&str], opaque: bool) -> Vec<u8> {
    let mut px = background(w, h, opaque);
    write_lines(&mut px, w, h, lines);
    let mut up = Vec::with_capacity(px.len());
    for row in px.chunks(w * 4).rev() {
        up.extend_from_slice(row);
    }
    up
}

/// The frame at the edge, the bars, the grey ramp, the dark box for the texts; rows from the top down.
fn background(w: usize, h: usize, opaque: bool) -> Vec<u8> {
    // white, yellow, cyan, green, magenta, red, blue, black: 75 %
    const BARS: [[u8; 3]; 8] = [[191, 191, 191], [191, 191, 0], [0, 191, 191], [0, 191, 0], [191, 0, 191], [191, 0, 0], [0, 0, 191], [0, 0, 0]];
    let mut px = vec![0u8; w * h * 4];
    let bottom = h - strip(h as i32) as usize;
    let ramp = bottom - h * 12 / 100;
    let (bx, by, bw, bh) = text_box(w, h);
    let edge = (h / 180).max(1);
    for y in 0..h {
        for x in 0..w {
            let boxed = (bx..bx + bw).contains(&x) && (by..by + bh).contains(&y);
            let rgb = if x < edge || y < edge || x >= w - edge || y >= h - edge {
                [255, 255, 255]
            } else if boxed {
                [12, 14, 40]
            } else if y < ramp {
                BARS[x * 8 / w]
            } else if y < bottom {
                // 0 to 100 % in 16 steps
                [((x * 16 / w) * 17) as u8; 3]
            } else {
                [0, 0, 0]
            };
            let luma = (rgb[0] as u32 * 54 + rgb[1] as u32 * 183 + rgb[2] as u32 * 19) / 256;
            let alpha = if opaque { 255 } else if boxed { 0 } else { luma as u8 };
            px[(y * w + x) * 4..][..4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], alpha]);
        }
    }
    px
}

/// The texts in the box: the name large, the rest below it.
fn write_lines(px: &mut [u8], w: usize, h: usize, lines: &[&str]) {
    let (bx, by, bw, bh) = text_box(w, h);
    let (tx, tw) = (bx + bw * 3 / 100, bw * 94 / 100);
    let part = bh / 10;
    let mut y = by + part / 2;
    for (k, line) in lines.iter().enumerate() {
        let th = if k == 0 { part * 4 } else { part * 17 / 10 };
        text(px, w, line, tx, y, tw, th, if k == 0 { [255, 255, 255, 255] } else { [255, 220, 60, 255] });
        y += th + part / 10;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_and_moves_with_the_clock() {
        let (w, h) = (768, 256);
        let px = picture(w, h, &["HDMI LED", "WALL", "LED - program", "768x256  50 FPS"], true);
        assert!(px.chunks(4).all(|p| p[3] == 255));
        assert_eq!(&px[..3], [255, 255, 255], "the frame is at the very edge");
        let key = picture(w, h, &["SDI 3", "", "", ""], false);
        let a = |x: usize, y: usize| key[((h - 1 - y) * w + x) * 4 + 3];
        assert_eq!((a(w / 2, h * 66 / 100), a(8, 8)), (0, 191), "the key: the box black, the white bar light grey");
        assert!(key.chunks(4).any(|p| p == [255, 255, 255, 255]), "and the text in it");
        let at = |t: f64| moving(768, 256, t, FrameRate::per_second(50));
        assert_eq!((at(0.0)[0].0, at(1.0)[0].0, at(2.5)[0].0), (0, 384, 192));
        assert!(at(0.5).len() < at(0.5 + 0.48).len() + 60, "only white where a digit is");
        // every size a show may have
        for (w, h) in [(16, 16), (96, 32), (1080, 1920), (3840, 2160)] {
            assert_eq!(picture(w, h, &["DECKLINK 3", "DECKLINK DUO (4)", "STAGE - keys", "X"], false).len(), w * h * 4);
        }
    }

    /// LATERNA_PICTURE=<file.png> cargo test identify_png -- --ignored
    #[test]
    #[ignore]
    fn identify_png() {
        let (w, h) = (1920usize, 1080usize);
        let mut px = picture(w, h, &["DeckLink 3", "DeckLink Duo (4) - 1080p50 fill", "STAGE - program", "1920x1080  50 FPS"], true);
        for (x, y, rw, rh) in moving(w as i32, h as i32, 13.06, FrameRate::per_second(50)) {
            for yy in y..(y + rh).min(h as i32) {
                for xx in x..(x + rw).min(w as i32) {
                    px[(yy as usize * w + xx as usize) * 4..][..4].copy_from_slice(&[255; 4]);
                }
            }
        }
        let down: Vec<u8> = px.chunks(w * 4).rev().flatten().copied().collect();
        std::fs::write(std::env::var("LATERNA_PICTURE").unwrap(), laterna_base_media::png::encode_rgba(w as u32, h as u32, &down)).unwrap();
    }
}
