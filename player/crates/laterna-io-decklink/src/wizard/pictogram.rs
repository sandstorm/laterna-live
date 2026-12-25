//! The pictogram of the card's bracket: its connectors left to right, what is on each below.

use laterna_core::api::wizard::CardPicture;

/// The DeckLink Duo 2 connectors as labelled on the bracket, left to right as the card sits in this machine; the
/// reference (clock) input follows.
pub(super) const DUO2_BRACKET: [&str; 4] = ["4", "2", "3", "1"];

/// Labels of the connectors left to right: the Duo 2 bracket, otherwise just numbered.
pub(super) fn bracket_labels(duo2: bool, count: usize) -> Vec<String> {
    if duo2 {
        DUO2_BRACKET.iter().map(|s| s.to_string()).collect()
    } else {
        (1..=count.max(1)).map(|i| i.to_string()).collect()
    }
}

/// One line as segments (text, highlighted).
pub(super) type Segs = Vec<(String, bool)>;

pub(super) const COL: usize = 16;
pub(super) const CLOCK: usize = 11;

pub(super) fn center(s: &str, w: usize) -> String {
    let n = s.chars().count();
    if n >= w {
        return s.chars().take(w).collect();
    }
    let l = (w - n) / 2;
    format!("{}{}{}", " ".repeat(l), s, " ".repeat(w - n - l))
}

/// `picture` as lines of text: the current connector is highlighted.
fn lines(picture: &CardPicture) -> Vec<Segs> {
    let n = picture.labels.len();
    let clock = if picture.clock { CLOCK } else { 0 };
    let inner = COL * n + clock;
    let row = |cell: &dyn Fn(usize) -> String, left: &str, right: &str, clock_cell: String, hl: bool| -> Segs {
        let mut v: Segs = vec![(left.to_string(), false)];
        for p in 0..n {
            v.push((cell(p), hl && picture.current == Some(p)));
        }
        if picture.clock {
            v.push((clock_cell, false));
        }
        v.push((right.to_string(), false));
        v
    };
    let mut out: Vec<Segs> = vec![];
    out.push(vec![(format!("  left{}right", " ".repeat(inner.saturating_sub(7))), false)]);
    out.push(vec![(format!(" ╭{}╮", "─".repeat(inner)), false)]);
    out.push(row(&|_| center("(◉)", COL), " │", "│", center("(◎)", CLOCK), true));
    out.push(row(&|p| center(&picture.labels[p], COL), " │", "│", center("clock", CLOCK), true));
    out.push(row(&|_| center("┬", COL).replace(' ', "─"), " ╰", "╯", "─".repeat(CLOCK), false));
    out.push(row(&|_| center("│", COL), "  ", "", String::new(), true));
    out.push(row(&|p| center(&picture.below[p], COL), "  ", "", String::new(), true));
    if let Some(c) = picture.current {
        out.push(row(&|p| if p == c { center("▲▲▲", COL) } else { " ".repeat(COL) }, "  ", "", String::new(), true));
    }
    out
}

/// `picture` drawn as plain text.
pub(super) fn plain(picture: &CardPicture) -> String {
    lines(picture)
        .iter()
        .map(|l| l.iter().map(|s| s.0.as_str()).collect::<String>().trim_end().to_string())
        .collect::<Vec<_>>()
        .join("\n")
}
