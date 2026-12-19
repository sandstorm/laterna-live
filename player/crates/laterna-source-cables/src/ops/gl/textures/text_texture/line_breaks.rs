//! Line layout of the TextTexture ops: trimming, automatic line breaks, "Maximize Size".

use crate::fonts;

/// JavaScript String.prototype.trim whitespace (close enough: Unicode White_Space + line terminators)
pub(super) fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

/// greedy word wrap of TextTexture v4..v6 (autoLineBreaks); v3 drops empty lines instead of keeping them
pub(super) fn auto_line_breaks(lines: &[String], max: f64, keep_empty: bool, measure: &dyn Fn(&str) -> f32) -> Vec<String> {
    let mut out = String::new();
    for line in lines {
        if line.is_empty() {
            if keep_empty {
                out.push('\n');
            }
            continue;
        }
        let mut sum = 0.0f64;
        for w in line.split(' ').filter(|w| !w.is_empty()) {
            let ww = measure(&format!("{w} ")) as f64;
            sum += ww;
            if sum > max {
                out.push('\n');
                sum = ww;
            }
            out.push_str(w);
            out.push(' ');
        }
        out.push('\n');
    }
    out.split('\n').map(String::from).collect()
}

/// removeEmptyLines (TextTexture v4)
pub(super) fn remove_trailing_empty(lines: &mut Vec<String>) {
    while lines.last().map(|l| l.is_empty() || l == "\n").unwrap_or(false) {
        lines.pop();
    }
}

/// "Maximize Size": shrink the font from the canvas width until all lines fit. Returns the
/// layout size and the size the canvas font ends up with (ctx.font ignores an invalid negative
/// size, so the last valid one stays).
pub(super) fn maximize_font_size(
    f: Option<&fonts::LoadedFont>,
    lines: &[String],
    (w, h): (f64, f64),
    step: f64,
    max_count: f64,
    height_of: &dyn Fn(f64) -> f64,
    mut ctx_size: f64,
) -> (f64, f64) {
    let mut fs = w;
    let mut count = 0.0;
    loop {
        count += 1.0;
        if count > max_count {
            break;
        }
        fs -= step;
        if fs >= 0.0 {
            ctx_size = fs;
        }
        let max_w = lines.iter().map(|l| f.map(|f| fonts::measure(f, ctx_size as f32, l)).unwrap_or(0.0) as f64).fold(0.0, f64::max);
        if !(max_w > w || height_of(fs) > h) {
            break;
        }
    }
    (fs, ctx_size)
}
