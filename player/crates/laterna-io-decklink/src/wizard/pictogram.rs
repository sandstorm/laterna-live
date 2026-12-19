//! The pictogram of the card's bracket: its connectors left to right, what is on each below.

use serde_json::{json, Value};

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

/// The card's connectors left to right as a drawing, with what is on each below; `current` is highlighted.
pub(super) struct Pic {
    pub(super) labels: Vec<String>,
    pub(super) duo2: bool,
    pub(super) below: Vec<String>,
    pub(super) current: Option<usize>,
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

impl Pic {
    pub(super) fn lines(&self) -> Vec<Segs> {
        let n = self.labels.len();
        let clock = if self.duo2 { CLOCK } else { 0 };
        let inner = COL * n + clock;
        let row = |cell: &dyn Fn(usize) -> String, left: &str, right: &str, clock_cell: String, hl: bool| -> Segs {
            let mut v: Segs = vec![(left.to_string(), false)];
            for p in 0..n {
                v.push((cell(p), hl && self.current == Some(p)));
            }
            if self.duo2 {
                v.push((clock_cell, false));
            }
            v.push((right.to_string(), false));
            v
        };
        let mut out: Vec<Segs> = vec![];
        out.push(vec![(format!("  left{}right", " ".repeat(inner.saturating_sub(7))), false)]);
        out.push(vec![(format!(" ╭{}╮", "─".repeat(inner)), false)]);
        out.push(row(&|_| center("(◉)", COL), " │", "│", center("(◎)", CLOCK), true));
        out.push(row(&|p| center(&self.labels[p], COL), " │", "│", center("clock", CLOCK), true));
        out.push(row(&|_| center("┬", COL).replace(' ', "─"), " ╰", "╯", "─".repeat(CLOCK), false));
        out.push(row(&|_| center("│", COL), "  ", "", String::new(), true));
        out.push(row(&|p| center(&self.below[p], COL), "  ", "", String::new(), true));
        if let Some(c) = self.current {
            out.push(row(&|p| if p == c { center("▲▲▲", COL) } else { " ".repeat(COL) }, "  ", "", String::new(), true));
        }
        out
    }

    pub(super) fn to_json(&self) -> Value {
        json!({"labels": self.labels, "clock": self.duo2, "below": self.below, "current": self.current})
    }

    pub(super) fn plain(&self) -> String {
        self.lines()
            .iter()
            .map(|l| l.iter().map(|s| s.0.as_str()).collect::<String>().trim_end().to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }
}
