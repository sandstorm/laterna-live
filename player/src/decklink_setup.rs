//! The wizard for DeckLink playout: on the switcher's Outputs page (`page`, live/setup.rs), or as `decklink-setup` in a
//! terminal (ratatui; numbered questions on plain lines otherwise).
//!
//! 1. Connectors: a test pattern naming each signal ("DUO (3)", "FILL - DUO (1)") goes to every output of the card;
//!    the user says, connector by connector from left to right on a pictogram of the bracket, what each monitor
//!    shows. The SDK doesn't report which physical connector a device sends on (Desktop Video Setup decides), so
//!    the wizard asks instead of guessing from the names.
//! 2. Video format (whether the card's keyer can be used: Duo 2 has no BGRA, so no keyer, in 1080p50/59.94/60).
//! 3. What should come out: fill + key by the keyer, fill + key as two outputs, or fill only. Switches the card's
//!    profile when needed, then asks for the connectors again.
//! Then it prints the cabling and the `play` command; on the page it shows the cabling and the outputs go on air.
//!
//! Flags (all optional): --goal synced|separate|fill, --mode 1080p50, --yes (accept the profile switch),
//! --test 0 (skip the test pattern), --simulate duo2-4dhd|duo2-2dfd|none (no card: fake configuration; the test
//! pattern is written as PNG files to --out <dir> instead).

use std::collections::HashMap;
use std::ffi::{c_char, c_int, CStr, CString};
use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde_json::{json, Value};

use crate::decklink::{self, DeckLinkOutput};

extern "C" {
    fn cn_dl_describe() -> *mut c_char;
    fn cn_dl_set_profile(index: c_int, id: *const c_char, err: *mut c_char, errlen: c_int) -> c_int;
}

#[derive(Clone, Debug)]
struct Device {
    index: usize,
    name: String,
    model: String,
    duplex: String,
    profile: String,
    ext_key: bool,
    playback: bool,
    profiles: Vec<(String, bool)>,
    /// SDI connector numbers (first = fill, second = key with the keyer), when known for the model
    connectors: Option<Vec<u32>>,
}

fn profile_label(id: &str) -> &'static str {
    match id {
        "4dhd" => "four devices, each SDI its own input or output",
        "2dfd" => "two devices, SDI 1+2 and SDI 3+4 (keyer: fill + key)",
        "2dhd" => "two half-duplex devices",
        "1dfd" => "one full-duplex device",
        "1dhd" => "one half-duplex device",
        _ => "unknown profile",
    }
}

/// Where the configuration comes from: the driver, or a simulated card for trying the wizard without hardware.
enum Source {
    Driver,
    Sim { profile: String, empty: bool },
}

impl Source {
    fn devices(&self) -> Vec<Device> {
        let text = match self {
            Source::Driver => unsafe {
                let p = cn_dl_describe();
                let s = CStr::from_ptr(p).to_string_lossy().into_owned();
                dl_free(p);
                s
            },
            Source::Sim { empty: true, .. } => String::new(),
            Source::Sim { profile, .. } => sim_describe(profile),
        };
        let mut devs = parse_describe(&text);
        let n = devs.len();
        for d in devs.iter_mut() {
            d.connectors = connectors(d, n);
        }
        devs
    }

    /// the card's configuration now
    #[cfg(feature = "live")]
    fn profile(&self) -> Option<String> {
        self.devices().first().map(|d| d.profile.clone())
    }

    fn set_profile(&mut self, dev: &Device, id: &str) -> Result<(), String> {
        match self {
            Source::Sim { profile, .. } => {
                *profile = id.to_string();
                Ok(())
            }
            Source::Driver => {
                let c = CString::new(id).unwrap();
                let mut err = vec![0 as c_char; 256];
                if unsafe { cn_dl_set_profile(dev.index as c_int, c.as_ptr(), err.as_mut_ptr(), err.len() as c_int) } == 0 {
                    Ok(())
                } else {
                    Err(unsafe { CStr::from_ptr(err.as_ptr()) }.to_string_lossy().into_owned())
                }
            }
        }
    }

    /// The device's output modes: (name, keyer possible = the card takes BGRA in this mode).
    fn modes(&self, dev: &Device) -> Vec<(String, bool)> {
        let text = match self {
            Source::Sim { .. } => SIM_MODES.to_string(),
            Source::Driver => decklink::list(),
        };
        let mut cur = None;
        let mut out = vec![];
        for line in text.lines() {
            if !line.starts_with(' ') {
                cur = line.split_once(':').and_then(|(i, _)| i.parse::<usize>().ok());
            } else if (cur == Some(dev.index) || matches!(self, Source::Sim { .. })) && line.len() > 18 && !line.contains("not supported") {
                // "    %-14s %-4s ...": the name may contain a space ("625i50 PAL")
                out.push((line[4..18].trim().to_string(), !line.contains("YUV only")));
            }
        }
        out
    }
}

fn dl_free(p: *mut c_char) {
    extern "C" {
        fn cn_dl_free(p: *mut std::ffi::c_void);
    }
    unsafe { cn_dl_free(p as *mut std::ffi::c_void) }
}

/// decklink-list's mode lines of a Duo 2 device.
const SIM_MODES: &str = "    525i59.94 NTSC ntsc   720x486     29.970 fps
    625i50 PAL     pal    720x576     25.000 fps
    1080p23.98     23ps  1920x1080    23.976 fps
    1080p24        24ps  1920x1080    24.000 fps
    1080p25        Hp25  1920x1080    25.000 fps
    1080p29.97     Hp29  1920x1080    29.970 fps
    1080p30        Hp30  1920x1080    30.000 fps
    1080p50        Hp50  1920x1080    50.000 fps  (YUV only: no keying)
    1080p59.94     Hp59  1920x1080    59.940 fps  (YUV only: no keying)
    1080p60        Hp60  1920x1080    60.000 fps  (YUV only: no keying)
    1080i50        Hi50  1920x1080    25.000 fps
    1080i59.94     Hi59  1920x1080    29.970 fps
    1080i60        Hi60  1920x1080    30.000 fps
    720p50         hp50  1280x720     50.000 fps
    720p59.94      hp59  1280x720     59.940 fps
    720p60         hp60  1280x720     60.000 fps
";

/// A Duo 2 as the driver reports it (four devices list in the order 1, 3, 2, 4).
fn sim_describe(profile: &str) -> String {
    let profiles = |dev: usize| {
        ["4dhd", "2dfd"].iter().map(|p| format!("profile\t{dev}\t{p}\t{}\n", (*p == profile) as u8)).collect::<String>()
    };
    let names: &[usize] = if profile == "2dfd" { &[1, 2] } else { &[1, 3, 2, 4] };
    names
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let (duplex, ext) = if profile == "2dfd" { ("dxfu", 1) } else { ("dxha", 0) };
            let sub = n - 1;
            let count = names.len();
            format!("device\t{i}\tDeckLink Duo ({n})\tDeckLink Duo 2\t{sub}\t{count}\t{duplex}\t{profile}\t{ext}\t0\t1\t{}\n{}", 1000 + i, profiles(i))
        })
        .collect()
}

fn parse_describe(text: &str) -> Vec<Device> {
    let mut devs: Vec<Device> = vec![];
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        match f.first() {
            Some(&"device") if f.len() >= 12 => devs.push(Device {
                index: f[1].parse().unwrap_or(0),
                name: f[2].into(),
                model: f[3].into(),
                duplex: f[6].into(),
                profile: f[7].into(),
                ext_key: f[8] == "1",
                playback: f[10] == "1",
                profiles: vec![],
                connectors: None,
            }),
            Some(&"profile") if f.len() >= 4 => {
                if let Some(d) = devs.iter_mut().find(|d| d.index.to_string() == f[1]) {
                    d.profiles.push((f[2].into(), f[3] == "1"));
                }
            }
            _ => {}
        }
    }
    devs
}

// ---- model knowledge ------------------------------------------------------------------------------------------

fn is_duo2(d: &Device) -> bool {
    d.model.contains("Duo 2")
}

/// "DeckLink Duo (3)" -> 3
fn name_number(name: &str) -> Option<u32> {
    name.rsplit_once('(')?.1.strip_suffix(')')?.trim().parse().ok()
}

/// The bracket labels a Duo 2 device sends on (fill first, then key with the keyer), as seen on a real card with
/// the wizard: four devices: "Duo (n)" on label n; two devices: "Duo (1)" fill on 3 + key on 1, "Duo (2)" fill on
/// 4 + key on 2. Only a guess for sorting the wizard's choices; Desktop Video Setup can map them differently.
fn connectors(d: &Device, devices: usize) -> Option<Vec<u32>> {
    if !is_duo2(d) {
        return None;
    }
    let n = name_number(&d.name)?;
    match (devices, n) {
        (4, _) => Some(vec![n]),
        (2, 1) => Some(vec![3, 1]),
        (2, 2) => Some(vec![4, 2]),
        _ => None,
    }
}

// ---- remembered answers -------------------------------------------------------------------------------------------

/// The connectors the user identified, per card and configuration, so the next run offers them first:
/// ~/.config/cables-native/decklink-connectors.json, { "<model>|<profile>|<devices>": ["FILL - DUO (2)", "", …] }.
fn memory_file() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))?;
    Some(base.join("cables-native").join("decklink-connectors.json"))
}

fn memory_key(devs: &[Device]) -> String {
    let mut names: Vec<&str> = devs.iter().filter(|d| usable(d)).map(|d| d.name.as_str()).collect();
    names.sort();
    format!("{}|{}|{}", devs[0].model, devs[0].profile, names.join(","))
}

fn recall(key: &str) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(memory_file()?).ok()?;
    let all: serde_json::Value = serde_json::from_str(&text).ok()?;
    Some(all.get(key)?.as_array()?.iter().map(|v| v.as_str().unwrap_or("").to_string()).collect())
}

fn remember(key: &str, texts: &[String]) {
    let Some(file) = memory_file() else { return };
    let mut all: serde_json::Value = std::fs::read_to_string(&file)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .filter(|v: &serde_json::Value| v.is_object())
        .unwrap_or_else(|| serde_json::json!({}));
    all[key] = serde_json::json!(texts);
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&file, serde_json::to_string_pretty(&all).unwrap_or_default() + "\n");
}

/// The DeckLink Duo 2 connectors as labelled on the bracket, left to right as the card sits in this machine; the
/// reference (clock) input follows.
const DUO2_BRACKET: [&str; 4] = ["4", "2", "3", "1"];

/// Labels of the connectors left to right: the Duo 2 bracket, otherwise just numbered.
fn bracket_labels(duo2: bool, count: usize) -> Vec<String> {
    if duo2 {
        DUO2_BRACKET.iter().map(|s| s.to_string()).collect()
    } else {
        (1..=count.max(1)).map(|i| i.to_string()).collect()
    }
}

/// The card as configured, as text lines.
fn state_lines(devs: &[Device]) -> Vec<String> {
    let profiles: Vec<String> =
        devs[0].profiles.iter().map(|(p, active)| if *active { format!("{} (active)", p) } else { p.clone() }).collect();
    let mut out = vec![format!("Card: {}, {} devices, profile {}: {}", devs[0].model, devs.len(), devs[0].profile, profile_label(&devs[0].profile))];
    if !profiles.is_empty() {
        out.push(format!("Profiles the card offers: {}", profiles.join(", ")));
    }
    for d in devs {
        out.push(format!(
            "  {}{}{}",
            d.name,
            if d.ext_key { "   keyer: fill + key" } else { "" },
            if usable(d) { "" } else { "   (no connector in this configuration)" }
        ));
    }
    out
}

/// What the device names suggest (Duo 2): per connector position, (device, role, its test pattern text).
fn expected(devs: &[Device], labels: &[String]) -> Vec<Option<Seen>> {
    let mut seen = vec![None; labels.len()];
    for d in devs.iter().filter(|d| usable(d)) {
        for (k, n) in d.connectors.iter().flatten().enumerate() {
            let role = if k == 0 { "FILL" } else { "KEY" };
            if let Some(p) = labels.iter().position(|l| *l == n.to_string()) {
                seen[p] = Some(Seen { device: d.index, role, text: signal_text(d, role) });
            }
        }
    }
    seen
}

/// The test pattern's text for a device's signal: "FILL - DUO (1)" / "KEY - DUO (1)" with the keyer, else "DUO (3)".
fn signal_text(d: &Device, role: &str) -> String {
    let up = short_name(d).to_uppercase();
    if d.ext_key { format!("{} - {}", role, up) } else { up }
}

/// What --decklink matches on: "Duo (3)" for "DeckLink Duo (3)" (the index order differs from the names).
fn short_name(d: &Device) -> String {
    d.name.strip_prefix("DeckLink ").unwrap_or(&d.name).to_string()
}

/// `decklink-list`: the card and its expected connectors after the mode list.
pub fn print_card() {
    let devs = Source::Driver.devices();
    if devs.is_empty() {
        return;
    }
    println!();
    for l in state_lines(&devs) {
        println!("{}", l);
    }
    if is_duo2(&devs[0]) {
        let labels = bracket_labels(true, 4);
        let seen = expected(&devs, &labels);
        let below = seen.iter().map(|s| s.as_ref().map_or("-".to_string(), |s| s.text.clone())).collect();
        println!("\nExpected connectors (Desktop Video Setup can route differently; mise r decklink:setup checks it):\n");
        println!("{}", Pic { labels, duo2: true, below, current: None }.plain());
    }
}

/// The device can send: playback, and not switched off by the connector mapping (Desktop Video Setup "None").
fn usable(d: &Device) -> bool {
    d.playback && d.duplex != "dxin"
}

// ---- pictogram ---------------------------------------------------------------------------------------------------

/// The card's connectors left to right as a drawing, with what is on each below; `current` is highlighted.
struct Pic {
    labels: Vec<String>,
    duo2: bool,
    below: Vec<String>,
    current: Option<usize>,
}

/// One line as segments (text, highlighted).
type Segs = Vec<(String, bool)>;

const COL: usize = 16;
const CLOCK: usize = 11;

fn center(s: &str, w: usize) -> String {
    let n = s.chars().count();
    if n >= w {
        return s.chars().take(w).collect();
    }
    let l = (w - n) / 2;
    format!("{}{}{}", " ".repeat(l), s, " ".repeat(w - n - l))
}

impl Pic {
    fn lines(&self) -> Vec<Segs> {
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

    fn to_json(&self) -> Value {
        json!({"labels": self.labels, "clock": self.duo2, "below": self.below, "current": self.current})
    }

    fn plain(&self) -> String {
        self.lines()
            .iter()
            .map(|l| l.iter().map(|s| s.0.as_str()).collect::<String>().trim_end().to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

// ---- terminal UI -------------------------------------------------------------------------------------------------

struct Item {
    label: String,
    hint: String,
    /// why it can't be chosen
    disabled: Option<String>,
}

fn item(label: impl Into<String>, hint: impl Into<String>) -> Item {
    Item { label: label.into(), hint: hint.into(), disabled: None }
}

/// One question: explanation, optional pictogram, a list to choose from.
struct Screen {
    step: String,
    text: Vec<String>,
    pic: Option<Pic>,
    prompt: String,
    items: Vec<Item>,
    initial: usize,
    /// ←/→ move between connectors
    arrows: bool,
}

impl Screen {
    fn to_json(&self, notes: &[String]) -> Value {
        json!({
            "step": self.step, "text": self.text, "pic": self.pic.as_ref().map(Pic::to_json), "prompt": self.prompt,
            "items": self.items.iter().map(|i| json!({"label": i.label, "hint": i.hint, "disabled": i.disabled})).collect::<Vec<_>>(),
            "initial": self.initial, "arrows": self.arrows, "notes": notes,
        })
    }
}

enum Choice {
    Pick(usize),
    Left,
    Right,
}

type Ask<'a> = dyn FnMut(Value) -> Result<Value, String> + 'a;

/// Full-screen ratatui UI in a terminal; numbered questions on plain lines otherwise (pipes, scripted runs).
enum Ui<'a> {
    /// the switcher's page: a question as JSON, its answer {"pick": n} | {"go": "left" | "right"}
    #[cfg_attr(not(feature = "live"), allow(dead_code))]
    Page { ask: &'a mut Ask<'a>, notes: Vec<String> },
    Tui { term: ratatui::DefaultTerminal, notes: Vec<String> },
    Plain(std::io::Lines<std::io::StdinLock<'static>>),
}

impl Drop for Ui<'_> {
    fn drop(&mut self) {
        if let Ui::Tui { .. } = self {
            ratatui::restore();
        }
    }
}

impl Ui<'_> {
    fn new() -> Ui<'static> {
        use std::io::IsTerminal;
        if std::io::stdin().is_terminal() && std::io::stdout().is_terminal() {
            Ui::Tui { term: ratatui::init(), notes: vec![] }
        } else {
            Ui::Plain(std::io::stdin().lock().lines())
        }
    }

    /// A message shown with the next question.
    fn note(&mut self, s: impl Into<String>) {
        match self {
            Ui::Tui { notes, .. } | Ui::Page { notes, .. } => notes.push(s.into()),
            Ui::Plain(_) => println!("  {}", s.into()),
        }
    }

    fn pick(&mut self, s: &Screen) -> Result<usize, String> {
        loop {
            if let Choice::Pick(i) = self.select(s)? {
                return Ok(i);
            }
        }
    }

    fn select(&mut self, s: &Screen) -> Result<Choice, String> {
        match self {
            Ui::Plain(lines) => plain_select(lines, s),
            Ui::Page { ask, notes } => loop {
                let a = ask(s.to_json(notes))?;
                let choice = match (a["pick"].as_u64(), a["go"].as_str()) {
                    (Some(i), _) if s.items.get(i as usize).is_some_and(|it| it.disabled.is_none()) => Choice::Pick(i as usize),
                    (_, Some("left")) if s.arrows => Choice::Left,
                    (_, Some("right")) if s.arrows => Choice::Right,
                    _ => continue,
                };
                notes.clear();
                return Ok(choice);
            },
            Ui::Tui { term, notes } => {
                use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
                let mut sel = s.initial.min(s.items.len().saturating_sub(1));
                loop {
                    term.draw(|f| draw_screen(f, s, sel, notes)).map_err(|e| e.to_string())?;
                    let Event::Key(k) = event::read().map_err(|e| e.to_string())? else { continue };
                    if k.kind != KeyEventKind::Press {
                        continue;
                    }
                    let n = s.items.len();
                    match k.code {
                        KeyCode::Up | KeyCode::Char('k') => sel = (sel + n - 1) % n,
                        KeyCode::Down | KeyCode::Char('j') => sel = (sel + 1) % n,
                        KeyCode::Enter if s.items[sel].disabled.is_none() => {
                            notes.clear();
                            return Ok(Choice::Pick(sel));
                        }
                        KeyCode::Left if s.arrows => {
                            notes.clear();
                            return Ok(Choice::Left);
                        }
                        KeyCode::Right if s.arrows => {
                            notes.clear();
                            return Ok(Choice::Right);
                        }
                        KeyCode::Esc | KeyCode::Char('q') => return Err("cancelled".into()),
                        KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => return Err("cancelled".into()),
                        _ => {}
                    }
                }
            }
        }
    }
}

fn draw_screen(f: &mut ratatui::Frame, s: &Screen, sel: usize, notes: &[String]) {
    use ratatui::style::{Color, Modifier, Style};
    use ratatui::text::{Line, Span};
    use ratatui::widgets::{Block, Paragraph, Wrap};
    let dim = Style::new().add_modifier(Modifier::DIM);
    let hl = Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD);
    let mut lines: Vec<Line> = vec![Line::from("")];
    for t in &s.text {
        lines.push(Line::from(format!(" {}", t)));
    }
    if let Some(p) = &s.pic {
        lines.push(Line::from(""));
        for segs in p.lines() {
            lines.push(Line::from(segs.into_iter().map(|(t, h)| if h { Span::styled(t, hl) } else { Span::raw(t) }).collect::<Vec<_>>()));
        }
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(format!(" {}", s.prompt), Style::new().add_modifier(Modifier::BOLD))));
    let mut sel_line = 0;
    for (i, it) in s.items.iter().enumerate() {
        let focus = i == sel;
        let mut st = if focus { hl } else { Style::new() };
        if it.disabled.is_some() {
            st = st.add_modifier(Modifier::DIM);
        }
        let mut spans = vec![Span::styled(format!(" {} {}", if focus { "▶" } else { " " }, it.label), st)];
        if !it.hint.is_empty() {
            spans.push(Span::styled(format!("   {}", it.hint), dim));
        }
        if focus {
            sel_line = lines.len();
        }
        lines.push(Line::from(spans));
        if focus {
            if let Some(r) = &it.disabled {
                lines.push(Line::from(Span::styled(format!("     {}", r), Style::new().fg(Color::Yellow))));
            }
        }
    }
    if !notes.is_empty() {
        lines.push(Line::from(""));
        for n in notes {
            lines.push(Line::from(Span::styled(format!(" {}", n), Style::new().fg(Color::Yellow))));
        }
    }
    let keys = if s.arrows { " ←/→ connector   ↑/↓ choose   Enter confirm   Esc quit " } else { " ↑/↓ choose   Enter confirm   Esc quit " };
    let block = Block::bordered().title(format!(" DeckLink setup ─ {} ", s.step)).title_bottom(Line::from(keys));
    let area = f.area();
    let visible = area.height.saturating_sub(2) as usize;
    let scroll = (sel_line + 3).saturating_sub(visible) as u16;
    f.render_widget(Paragraph::new(lines).block(block).wrap(Wrap { trim: false }).scroll((scroll, 0)), area);
}

fn plain_select(lines: &mut std::io::Lines<std::io::StdinLock<'static>>, s: &Screen) -> Result<Choice, String> {
    println!("\n── {} {}", s.step, "─".repeat(70usize.saturating_sub(s.step.chars().count())));
    for t in &s.text {
        println!("  {}", t);
    }
    if let Some(p) = &s.pic {
        println!("\n{}", p.plain());
    }
    println!("\n  {}", s.prompt);
    for (i, it) in s.items.iter().enumerate() {
        let hint = if it.hint.is_empty() { String::new() } else { format!("   ({})", it.hint) };
        let off = if it.disabled.is_some() { "   [not possible]" } else { "" };
        println!("    {:>2}  {}{}{}", i + 1, it.label, hint, off);
    }
    loop {
        print!("  [{}]: ", s.initial + 1);
        std::io::stdout().flush().ok();
        let a = match lines.next() {
            Some(Ok(l)) => l.trim().to_string(),
            _ => {
                println!();
                String::new()
            }
        };
        let i = if a.is_empty() {
            s.initial
        } else {
            match a.parse::<usize>() {
                Ok(n) if (1..=s.items.len()).contains(&n) => n - 1,
                _ => {
                    println!("  1-{}", s.items.len());
                    continue;
                }
            }
        };
        if let Some(r) = &s.items[i].disabled {
            println!("  {}", r);
            if a.is_empty() {
                return Err(r.clone());
            }
            continue;
        }
        return Ok(Choice::Pick(i));
    }
}

// ---- wizard --------------------------------------------------------------------------------------------------------

#[derive(Clone)]
struct Out {
    device: Device,
    kind: &'static str, // fill | key | fillkey
}

/// One connector's signal: device index and role ("FILL", or "KEY" from the keyer), and the test pattern's text.
#[derive(Clone)]
struct Seen {
    device: usize,
    role: &'static str,
    text: String,
}

/// What is where, connector by connector from left to right.
struct Map {
    labels: Vec<String>,
    duo2: bool,
    seen: Vec<Option<Seen>>,
    tested: bool,
}

impl Map {
    fn at(&self, device: usize, role: &str) -> Option<usize> {
        self.seen.iter().position(|s| s.as_ref().is_some_and(|s| s.device == device && s.role == role))
    }
}

/// Shows a test pattern with its name on every output of the card and asks, connector by connector from left to
/// right, what the monitor there shows. Without the test: what the device names suggest (Duo 2), unchecked.
fn identify(
    src: &Source, devs: &[Device], ui: &mut Ui<'_>, f: &HashMap<String, String>, simulated: bool, step: &str, intro: &[String],
) -> Result<Map, String> {
    let active: Vec<&Device> = devs.iter().filter(|d| usable(d)).collect();
    if active.is_empty() {
        return Err("no device of the card can send in this configuration (Desktop Video Setup > Connectors)".into());
    }
    let duo2 = is_duo2(active[0]);
    // the pattern's format: one every SDI monitor shows and the keyer can use
    let modes = src.modes(active[0]);
    let any_keyer = active.iter().any(|d| d.ext_key);
    let prefer: &[&str] = if any_keyer { &["1080p25", "1080i50"] } else { &["1080p50", "1080p25"] };
    let mode = prefer
        .iter()
        .find(|m| modes.iter().any(|(x, k)| x == *m && (*k || !any_keyer)))
        .map(|m| m.to_string())
        .or_else(|| modes.iter().find(|(_, k)| *k).map(|(m, _)| m.clone()))
        .unwrap_or_else(|| "1080p25".into());
    let roles = |d: &Device| -> Vec<&'static str> { if d.ext_key { vec!["FILL", "KEY"] } else { vec!["FILL"] } };
    let labels = bracket_labels(duo2, active.iter().map(|d| roles(d).len()).sum());
    let n = labels.len();
    let mut map = Map { labels, duo2, seen: vec![None; n], tested: false };

    let test = match f.get("test") {
        Some(v) => v != "0",
        None => {
            let mut text = intro.to_vec();
            text.extend([
                "Which connector a device sends on depends on Blackmagic Desktop Video Setup (Connectors tab), so the wizard doesn't guess: every output shows a test pattern with its name, and you say, connector by connector from left to right, what the monitor plugged into it shows.".to_string(),
            ]);
            let items = vec![item("Yes, show it", "then say what each monitor shows"), item("No, skip", "use the expected mapping, not checked")];
            let prompt = format!("Show the test pattern ({}) on all outputs now?", mode);
            ui.pick(&Screen { step: step.into(), text, pic: None, prompt, items, initial: 0, arrows: false })? == 0
        }
    };
    if !test {
        if duo2 {
            map.seen = expected(devs, &map.labels);
        }
        return Ok(map);
    }

    let pattern_items: Vec<(String, String, String)> = active
        .iter()
        .map(|d| {
            let kind = if d.ext_key { "fillkey" } else { "fill" };
            let key = if d.ext_key { signal_text(d, "KEY") } else { String::new() };
            (format!("{}:{}:{}", short_name(d), mode, kind), signal_text(d, "FILL"), key)
        })
        .collect();
    let (on_air, ok, notes) = test_pattern(&pattern_items, simulated, f.get("out"))?;
    for m in notes {
        ui.note(m);
    }
    let shown: Vec<Seen> = active
        .iter()
        .enumerate()
        .filter(|(i, _)| ok.contains(i))
        .flat_map(|(_, d)| roles(d).into_iter().map(|role| Seen { device: d.index, role, text: signal_text(d, role) }))
        .collect();

    let key = memory_key(devs);
    let remembered = recall(&key);
    let likely: Vec<Option<String>> =
        if duo2 { expected(devs, &map.labels).into_iter().map(|s| s.map(|s| s.text)).collect() } else { vec![None; n] };
    let mut answered = vec![false; n];
    let mut p = 0;
    loop {
        let below = |cur: Option<usize>, map: &Map| -> Vec<String> {
            (0..n)
                .map(|q| {
                    if answered[q] {
                        map.seen[q].as_ref().map_or("-".to_string(), |s| s.text.clone())
                    } else if cur == Some(q) {
                        "?".to_string()
                    } else {
                        String::new()
                    }
                })
                .collect()
        };
        if p >= n {
            let pic = Pic { labels: map.labels.clone(), duo2, below: below(None, &map), current: None };
            let items = vec![item("Yes, continue", ""), item("No, go through the connectors again", "")];
            let text = vec!["All connectors answered.".to_string()];
            match ui.select(&Screen { step: step.into(), text, pic: Some(pic), prompt: "Is this what the monitors show?".into(), items, initial: 0, arrows: true })? {
                Choice::Pick(0) => break,
                Choice::Pick(_) => {
                    p = 0;
                    map.seen = vec![None; n];
                    answered = vec![false; n];
                }
                Choice::Left => p = n - 1,
                Choice::Right => {}
            }
            continue;
        }
        // offer what isn't already on another connector, the likely answer first: last time's, else the expected one
        let mut options: Vec<Option<&Seen>> = shown
            .iter()
            .filter(|s| !map.seen.iter().enumerate().any(|(q, o)| q != p && o.as_ref().is_some_and(|o| o.text == s.text)))
            .map(Some)
            .collect();
        options.push(None);
        let rank = |o: &Option<&Seen>| -> u8 {
            let t = o.map_or("", |s| s.text.as_str());
            if remembered.as_ref().and_then(|r| r.get(p)).is_some_and(|r| r == t) {
                0
            } else if o.is_some() && likely[p].as_deref() == Some(t) {
                1
            } else if o.is_some() {
                2
            } else {
                3
            }
        };
        options.sort_by_key(|o| rank(o));
        let items: Vec<Item> = options
            .iter()
            .map(|o| {
                let hint = match rank(o) {
                    0 => "as last time",
                    1 => "expected",
                    _ => "",
                };
                match o {
                    Some(s) => item(s.text.clone(), hint),
                    None => item("nothing / no monitor here", if hint.is_empty() { "skip this connector" } else { hint }),
                }
            })
            .collect();
        let initial = if answered[p] {
            options.iter().position(|o| o.map(|s| &s.text) == map.seen[p].as_ref().map(|s| &s.text)).unwrap_or(0)
        } else {
            0
        };
        let pic = Pic { labels: map.labels.clone(), duo2, below: below(Some(p), &map), current: Some(p) };
        let text = vec![
            format!("The test pattern is on air. Connector {} of {} from the left (labelled \"{}\"):", p + 1, n, map.labels[p]),
            "look at the monitor plugged into it.".to_string(),
        ];
        match ui.select(&Screen { step: step.into(), text, pic: Some(pic), prompt: "Its monitor shows:".into(), items, initial, arrows: true })? {
            Choice::Pick(i) => {
                map.seen[p] = options[i].cloned();
                answered[p] = true;
                p += 1;
            }
            Choice::Left => p = p.saturating_sub(1),
            Choice::Right => p += 1,
        }
    }
    on_air.stop()?;
    map.tested = true;
    // (a simulated card has the real one's name)
    if !simulated {
        remember(&key, &map.seen.iter().map(|s| s.as_ref().map_or(String::new(), |s| s.text.clone())).collect::<Vec<_>>());
    }
    if map.seen.iter().all(|s| s.is_none()) {
        ui.note(format!("Nothing seen: check that the monitors take {} and the connector mapping in Desktop Video Setup.", mode));
    }
    Ok(map)
}

/// What came out of the questions.
struct Outcome {
    devs: Vec<Device>,
    map: Map,
    mode: String,
    goal: usize,
    outs: Vec<Out>,
    /// per connector: the monitor input its cable goes to
    below: Vec<String>,
    /// the same in words, a line per cable
    lines: Vec<String>,
}

pub fn run(f: &HashMap<String, String>) -> Result<(), String> {
    let mut src = source(f);
    let o = wizard(f, &mut src, Ui::new)?;
    report(&o);
    Ok(())
}

/// The wizard on the switcher's page. Its last question is {"result": {"mode", "goal", "checked", "found", "cables" (pictograms),
/// "lines", "outputs": [{"decklink": spec, "names": [what a spec may call the device]}], "switched"}}; its answer
/// (which ME and feed) comes back merged into the result. Not finished: a switched card is switched back.
#[cfg(feature = "live")]
pub fn page(simulate: bool, ask: &mut dyn FnMut(Value) -> Result<Value, String>) -> Result<Value, String> {
    let mut f = HashMap::new();
    if simulate {
        f.insert("simulate".to_string(), "duo2-4dhd".to_string());
        f.insert("out".to_string(), std::env::temp_dir().to_string_lossy().into_owned());
    }
    page_with(&mut source(&f), &f, ask)
}

#[cfg(feature = "live")]
fn page_with(src: &mut Source, f: &HashMap<String, String>, ask: &mut dyn FnMut(Value) -> Result<Value, String>) -> Result<Value, String> {
    let before = src.profile();
    let r = wizard(f, src, || Ui::Page { ask: &mut *ask, notes: vec![] }).and_then(|o| {
        let goal = ["synced", "separate", "fill"][o.goal];
        let pic = |below: Vec<String>| Pic { labels: o.map.labels.clone(), duo2: o.map.duo2, below, current: None }.to_json();
        let outputs: Vec<Value> = o
            .outs
            .iter()
            .map(|x| json!({"decklink": format!("{}:{}:{}", x.device.index, o.mode, x.kind), "names": [x.device.index.to_string(), short_name(&x.device), x.device.name]}))
            .collect();
        let mut result = json!({
            "mode": o.mode, "goal": goal, "checked": o.map.tested,
            "found": pic(o.found()), "cables": pic(o.below.clone()), "lines": o.lines.iter().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>(),
            "outputs": outputs, "switched": src.profile() != before,
        });
        let a = ask(json!({"result": result.clone()}))?;
        for k in ["me", "feed"] {
            result[k] = a[k].clone();
        }
        Ok(result)
    });
    r.map_err(|e| match (&before, src.profile()) {
        (Some(b), Some(now)) if *b != now => match src.devices().first().map(|d| src.set_profile(d, b)) {
            Some(Ok(())) => format!("{}; the card is switched back to \"{}\"", e, b),
            _ => format!("{}; the card stays switched to \"{}\"", e, now),
        },
        _ => e,
    })
}

fn source(f: &HashMap<String, String>) -> Source {
    match f.get("simulate").map(|s| s.as_str()) {
        Some("none") => Source::Sim { profile: String::new(), empty: true },
        Some("duo2-2dfd") => Source::Sim { profile: "2dfd".into(), empty: false },
        Some(_) => Source::Sim { profile: "4dhd".into(), empty: false },
        None => Source::Driver,
    }
}

/// Asks everything; `open`: where (only once there is a card).
fn wizard<'a>(f: &HashMap<String, String>, src: &mut Source, open: impl FnOnce() -> Ui<'a>) -> Result<Outcome, String> {
    let simulated = matches!(src, Source::Sim { .. });
    let driver = if simulated {
        "Simulated card: nothing is sent to hardware.".to_string()
    } else {
        match decklink::driver_version() {
            Some(v) => format!("Desktop Video driver {}", v),
            None => return Err("no DeckLink driver: install Blackmagic Desktop Video, then run this again".into()),
        }
    };
    let mut devs = src.devices();
    if devs.is_empty() {
        return Err("no DeckLink device found. Check:\n  - the card is seated and powered (Thunderbolt / PCIe chassis on)\n  \
                    - Blackmagic Desktop Video Setup lists it (then it is a driver or permission problem)\n  \
                    - macOS: System Settings > Privacy & Security allows the Blackmagic system extension"
            .into());
    }

    let mut ui = open();
    let mut intro = vec![driver];
    intro.extend(state_lines(&devs));
    intro.push(String::new());
    let mut map = identify(src, &devs, &mut ui, f, simulated, "Step 1 of 3: Connectors", &intro)?;

    // step 2: video format: it decides whether the card's keyer can be used
    let first = devs.iter().find(|d| usable(d)).unwrap().clone();
    let modes = src.modes(&first);
    let mode = match f.get("mode") {
        Some(m) => m.clone(),
        None => {
            let text = vec![
                "Every device on an SDI line has to run the same format: check what your mixer, recorder or monitor is set to. p = progressive (full frames), i = interlaced (half frames).".to_string(),
                "Formats with the keyer can make fill + key on the card itself (frame-exact). Without it (1080p50/59.94/60 on the Duo 2), fill + key goes out as two separate outputs, which works too.".to_string(),
            ];
            let items =
                modes.iter().map(|(m, k)| item(m.clone(), if *k { "keyer possible" } else { "no keyer: fill + key as two outputs" })).collect();
            let initial = modes.iter().position(|(m, _)| m == "1080p50").unwrap_or(0);
            let i = ui.pick(&Screen { step: "Step 2 of 3: Video format".into(), text, pic: None, prompt: "Format:".into(), items, initial, arrows: false })?;
            modes[i].0.clone()
        }
    };
    let keyer_mode = modes.iter().find(|(m, _)| m.eq_ignore_ascii_case(&mode)).map_or(true, |(_, k)| *k);

    // step 3: what should come out
    let goal = match f.get("goal").map(|s| s.as_str()) {
        Some("synced") => 0,
        Some("separate") => 1,
        Some("fill") => 2,
        _ => {
            let text = vec![
                format!("Format: {}", mode),
                String::new(),
                "Fill = the picture itself. Key = a black-and-white picture of the transparency: white where the graphic is visible, black where it is transparent. A keyer or vision mixer combines both over the camera picture. Fill + key always needs two SDI cables; the question is who makes the key signal.".to_string(),
            ];
            let mut synced = item("fill + key from the card's keyer", "2 SDI cables, always frame-exact");
            if !keyer_mode {
                synced.disabled = Some(format!("Not in {}: the card takes it only without alpha. Take the next option, or run again with a keyer format (e.g. 1080p25).", mode));
            }
            let items = vec![
                synced,
                item("fill + key as two separate outputs", "2 SDI cables, every format, both start on the same frame"),
                item("only the picture, no transparency", "1 SDI cable"),
            ];
            let initial = if keyer_mode { 0 } else { 1 };
            ui.pick(&Screen { step: "Step 3 of 3: What should come out".into(), text, pic: None, prompt: "Output:".into(), items, initial, arrows: false })?
        }
    };
    if goal == 0 && !keyer_mode {
        return Err(format!("fill + key by the card is not possible in {}; choose two separate outputs or another format", mode));
    }

    // card configuration: switch when it doesn't fit, then identify again (the mapping changes with it)
    let has = |devs: &[Device], p: &str| devs[0].profiles.iter().any(|(id, _)| id == p);
    let keyers = |devs: &[Device]| devs.iter().filter(|d| d.ext_key && usable(d)).count();
    let outputs = |devs: &[Device]| devs.iter().filter(|d| usable(d)).count();
    let want: Option<Option<&str>> = match goal {
        0 if keyers(&devs) == 0 => Some(["2dfd", "1dfd"].into_iter().find(|p| has(&devs, p))),
        1 if outputs(&devs) < 2 => Some(["4dhd", "2dhd"].into_iter().find(|p| has(&devs, p))),
        _ => None,
    };
    if let Some(want) = want {
        let Some(want) = want else {
            return Err("the card offers no configuration for this; check Blackmagic Desktop Video Setup".into());
        };
        if !f.contains_key("yes") {
            let text = vec![
                format!("For this the card has to be switched to \"{}\": {}.", want, profile_label(want)),
                "That changes the card for every application; close other apps using it first.".to_string(),
                "The connectors change with it, so the wizard asks once more what is where.".to_string(),
            ];
            let items = vec![item("Switch the card now", ""), item("Cancel", "switch it yourself in Desktop Video Setup")];
            if ui.pick(&Screen { step: "Card configuration".into(), text, pic: None, prompt: "Switch?".into(), items, initial: 0, arrows: false })? != 0 {
                return Err("not switched".into());
            }
        }
        src.set_profile(&devs[0], want)?;
        devs = src.devices();
        if goal == 0 {
            if let Some(k) = devs.iter().find(|d| d.ext_key && usable(d)) {
                if !src.modes(k).iter().any(|(m, keyer)| *keyer && m.eq_ignore_ascii_case(&mode)) {
                    return Err(format!("after switching, {} still can't use the keyer in {}; choose two separate outputs or another format", k.name, mode));
                }
            }
        }
        let mut intro = vec![format!("Switched to \"{}\".", want)];
        intro.extend(state_lines(&devs));
        intro.push(String::new());
        map = identify(src, &devs, &mut ui, f, simulated, "Connectors again (new configuration)", &intro)?;
    }
    drop(ui);

    // the outputs: the devices in the order of their connectors, left to right; untested: by name
    let usable_devs: Vec<&Device> = devs.iter().filter(|d| usable(d)).collect();
    let order: Vec<&Device> = if map.tested {
        let mut v: Vec<(usize, &Device)> = usable_devs.iter().filter_map(|d| map.at(d.index, "FILL").map(|p| (p, *d))).collect();
        v.sort_by_key(|x| x.0);
        v.into_iter().map(|x| x.1).collect()
    } else {
        let mut v = usable_devs.clone();
        v.sort_by_key(|d| name_number(&d.name).unwrap_or(99));
        v
    };
    let outs: Vec<Out> = match goal {
        0 => vec![Out { device: (*order.iter().find(|d| d.ext_key).ok_or("no output with the keyer seen")?).clone(), kind: "fillkey" }],
        1 => {
            if order.len() < 2 {
                return Err("fill + key needs two outputs, and fewer were seen: connect monitors to two connectors and run again".into());
            }
            vec![Out { device: order[0].clone(), kind: "fill" }, Out { device: order[1].clone(), kind: "key" }]
        }
        _ => vec![Out { device: (*order.first().ok_or("no output seen")?).clone(), kind: "fill" }],
    };

    let mut below = vec!["-".to_string(); map.labels.len()];
    let mut lines = vec![];
    for o in &outs {
        let roles: &[(&str, &str)] = match o.kind {
            "fillkey" => &[("FILL", "FILL"), ("KEY", "KEY")],
            "key" => &[("KEY", "FILL")], // a separate key output sends on the device's own connector
            _ => &[("FILL", "FILL")],
        };
        for (what, role) in roles {
            match map.at(o.device.index, role) {
                Some(p) => {
                    below[p] = format!("{} monitor", what);
                    lines.push(format!(
                        "  {:<4}  connector {} from the left (labelled \"{}\")  ->  {} input of the mixer   [{}]",
                        what, p + 1, map.labels[p], what.to_lowercase(), o.device.name
                    ));
                }
                None => lines.push(format!(
                    "  {:<4}  connector not known{}   [{}]",
                    what,
                    if map.tested { " (skipped): run again with a monitor on it" } else { "" },
                    o.device.name
                )),
            }
        }
    }
    Ok(Outcome { devs, map, mode, goal, outs, below, lines })
}

impl Outcome {
    /// What each connector sends.
    fn found(&self) -> Vec<String> {
        self.map.seen.iter().map(|s| s.as_ref().map_or("-".to_string(), |s| s.text.clone())).collect()
    }
}

/// The result, printed so it stays in the terminal.
fn report(o: &Outcome) {
    let Outcome { devs, map, mode, goal, outs, below, lines } = o;
    println!("DeckLink setup: {}\n", mode);
    // everything found on the card, then the cabling for this setup
    let name_of = |i: usize| devs.iter().find(|d| d.index == i).map_or(String::new(), |d| d.name.clone());
    println!("  {}:\n", if map.tested { "What each connector sends (as you saw it on the monitors)" } else { "What each connector sends (expected, not checked)" });
    println!("{}\n", Pic { labels: map.labels.clone(), duo2: map.duo2, below: o.found(), current: None }.plain());
    for (p, s) in map.seen.iter().enumerate() {
        let what = match s {
            Some(s) if s.role == "KEY" => format!("{}: key of the keyer", name_of(s.device)),
            Some(s) if devs.iter().any(|d| d.index == s.device && d.ext_key) => format!("{}: fill of the keyer", name_of(s.device)),
            Some(s) => format!("{}", name_of(s.device)),
            None if map.tested => "nothing seen (skipped)".to_string(),
            None => "-".to_string(),
        };
        println!("    connector {} from the left (labelled \"{}\"):  {}", p + 1, map.labels[p], what);
    }
    println!("\n  Your cables for this setup:\n");
    println!("{}\n", Pic { labels: map.labels.clone(), duo2: map.duo2, below: below.clone(), current: None }.plain());
    for l in lines {
        println!("{}", l);
    }
    if *goal != 2 {
        println!("\n  For a useful key the patch needs a transparent background: MainLoop \"Transparent\" on, ClearColor alpha 0.");
        println!("  The fill is premultiplied: set the keyer / mixer to \"premultiplied\" (\"shaped\") fill.");
    }
    let specs: Vec<String> = outs.iter().map(|o| format!("{}:{}:{}", short_name(&o.device), mode, o.kind)).collect();
    println!("\n  Play the fill + key test patch (alpha steps 100 / 50 / 25 %, a lower third, a moving circle):\n");
    println!("    mise r player:play --no-window --decklink \"{}\"\n", specs.join(","));
    println!("  Your own patch: add --patch <patch.json>. Stop with Ctrl+C.\n");
}

/// The running test pattern: a thread sends it until stopped (also when dropped).
struct Pattern {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<Result<(), String>>>,
}

impl Pattern {
    fn stop(mut self) -> Result<(), String> {
        self.halt()
    }

    fn halt(&mut self) -> Result<(), String> {
        self.stop.store(true, Ordering::Relaxed);
        match self.thread.take() {
            Some(t) => t.join().map_err(|_| "test pattern thread panicked".to_string())?,
            None => Ok(()),
        }
    }
}

impl Drop for Pattern {
    fn drop(&mut self) {
        let _ = self.halt();
    }
}

/// Starts the test pattern (spec, fill text, key text) on the outputs, each opened on its own (simulated: writes
/// PNGs). Returns once it is on air, with the items that are and notes about the others.
fn test_pattern(
    items: &[(String, String, String)], simulated: bool, out_dir: Option<&String>,
) -> Result<(Pattern, Vec<usize>, Vec<String>), String> {
    let specs: Vec<String> = items.iter().map(|i| i.0.clone()).collect();
    let frames: Vec<(String, String)> = items.iter().map(|i| (i.1.clone(), i.2.clone())).collect();
    if simulated {
        let dir = out_dir.cloned().unwrap_or_else(|| ".".into());
        for (n, (fill, key)) in frames.iter().enumerate() {
            let (w, h) = (1920, 1080);
            let bgra = pattern(w, h, fill, key);
            let rgba: Vec<u8> = bgra.chunks(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
            let keyimg: Vec<u8> = bgra.chunks(4).flat_map(|p| [p[3], p[3], p[3], 255]).collect();
            let base = format!("{}/decklink-test-{}", dir, n);
            std::fs::write(format!("{}-fill.png", base), crate::png::encode_rgba(w as u32, h as u32, &rgba)).map_err(|e| e.to_string())?;
            if !key.is_empty() {
                std::fs::write(format!("{}-key.png", base), crate::png::encode_rgba(w as u32, h as u32, &keyimg)).map_err(|e| e.to_string())?;
            }
        }
        let note = format!("(simulated: pattern written to {}/decklink-test-*.png)", dir);
        return Ok((Pattern { stop: Arc::new(AtomicBool::new(false)), thread: None }, (0..items.len()).collect(), vec![note]));
    }
    let stop = Arc::new(AtomicBool::new(false));
    let (tx, rx) = std::sync::mpsc::channel::<(Vec<usize>, Vec<String>)>();
    let st = stop.clone();
    let thread = std::thread::spawn(move || -> Result<(), String> {
        let (mut opened, mut ok, mut failed) = (vec![], vec![], vec![]);
        for (i, spec) in specs.iter().enumerate() {
            match DeckLinkOutput::open(spec) {
                Ok(o) => {
                    opened.push((i, o));
                    ok.push(i);
                }
                Err(e) => failed.push(format!("skipped: {}", e)),
            }
        }
        let _ = tx.send((ok, failed));
        if opened.is_empty() {
            return Ok(());
        }
        let (w, h) = opened[0].1.size_cpu();
        let images: Vec<Vec<u8>> = frames.iter().map(|(fill, key)| pattern(w, h, fill, key)).collect();
        while !st.load(Ordering::Relaxed) {
            for (i, o) in opened.iter_mut() {
                o.send_cpu(&images[*i], w as usize * 4)?;
            }
        }
        Ok(())
    });
    let (ok, failed) = rx.recv().map_err(|_| "test pattern thread ended".to_string())?;
    let pat = Pattern { stop, thread: Some(thread) };
    if ok.is_empty() {
        return Err(format!("no output could show the test pattern: {}", failed.join("; ")));
    }
    Ok((pat, ok, failed))
}

// ---- pattern -------------------------------------------------------------------------------------------------------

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

/// Draws `s` with the 5x7 font, scaled to fit (x, y, bw, bh), centred.
fn text(px: &mut [u8], w: usize, s: &str, x: usize, y: usize, bw: usize, bh: usize, c: [u8; 4]) {
    let n = s.chars().count().max(1);
    let scale = (bw / (n * 6)).min(bh / 8).max(1);
    let (tw, th) = (n * 6 * scale, 7 * scale);
    let (ox, oy) = (x + bw.saturating_sub(tw) / 2, y + bh.saturating_sub(th) / 2);
    for (i, ch) in s.chars().enumerate() {
        let rows = glyph(ch);
        for (r, row) in rows.iter().enumerate() {
            for (col, b) in row.bytes().enumerate() {
                if b != b'#' {
                    continue;
                }
                for dy in 0..scale {
                    for dx in 0..scale {
                        let (px_x, px_y) = (ox + (i * 6 + col) * scale + dx, oy + r * scale + dy);
                        let o = (px_y * w + px_x) * 4;
                        if o + 4 <= px.len() {
                            px[o..o + 4].copy_from_slice(&c);
                        }
                    }
                }
            }
        }
    }
}

fn glyph(c: char) -> [&'static str; 7] {
    match c.to_ascii_uppercase() {
        'A' => [" ### ", "#   #", "#   #", "#####", "#   #", "#   #", "#   #"],
        'B' => ["#### ", "#   #", "#   #", "#### ", "#   #", "#   #", "#### "],
        'C' => [" ####", "#    ", "#    ", "#    ", "#    ", "#    ", " ####"],
        'D' => ["#### ", "#   #", "#   #", "#   #", "#   #", "#   #", "#### "],
        'E' => ["#####", "#    ", "#    ", "#### ", "#    ", "#    ", "#####"],
        'F' => ["#####", "#    ", "#    ", "#### ", "#    ", "#    ", "#    "],
        'G' => [" ####", "#    ", "#    ", "#  ##", "#   #", "#   #", " ### "],
        'H' => ["#   #", "#   #", "#   #", "#####", "#   #", "#   #", "#   #"],
        'I' => [" ### ", "  #  ", "  #  ", "  #  ", "  #  ", "  #  ", " ### "],
        'J' => ["  ###", "    #", "    #", "    #", "    #", "#   #", " ### "],
        'K' => ["#   #", "#  # ", "# #  ", "##   ", "# #  ", "#  # ", "#   #"],
        'L' => ["#    ", "#    ", "#    ", "#    ", "#    ", "#    ", "#####"],
        'M' => ["#   #", "## ##", "# # #", "#   #", "#   #", "#   #", "#   #"],
        'N' => ["#   #", "##  #", "# # #", "#  ##", "#   #", "#   #", "#   #"],
        'O' => [" ### ", "#   #", "#   #", "#   #", "#   #", "#   #", " ### "],
        'P' => ["#### ", "#   #", "#   #", "#### ", "#    ", "#    ", "#    "],
        'Q' => [" ### ", "#   #", "#   #", "#   #", "# # #", "#  # ", " ## #"],
        'R' => ["#### ", "#   #", "#   #", "#### ", "# #  ", "#  # ", "#   #"],
        'S' => [" ####", "#    ", "#    ", " ### ", "    #", "    #", "#### "],
        'T' => ["#####", "  #  ", "  #  ", "  #  ", "  #  ", "  #  ", "  #  "],
        'U' => ["#   #", "#   #", "#   #", "#   #", "#   #", "#   #", " ### "],
        'V' => ["#   #", "#   #", "#   #", "#   #", "#   #", " # # ", "  #  "],
        'W' => ["#   #", "#   #", "#   #", "#   #", "# # #", "## ##", "#   #"],
        'X' => ["#   #", "#   #", " # # ", "  #  ", " # # ", "#   #", "#   #"],
        'Y' => ["#   #", "#   #", " # # ", "  #  ", "  #  ", "  #  ", "  #  "],
        'Z' => ["#####", "    #", "   # ", "  #  ", " #   ", "#    ", "#####"],
        '0' => [" ### ", "#   #", "#  ##", "# # #", "##  #", "#   #", " ### "],
        '1' => ["  #  ", " ##  ", "  #  ", "  #  ", "  #  ", "  #  ", " ### "],
        '2' => [" ### ", "#   #", "    #", "   # ", "  #  ", " #   ", "#####"],
        '3' => ["#### ", "    #", "    #", " ### ", "    #", "    #", "#### "],
        '4' => ["   # ", "  ## ", " # # ", "#  # ", "#####", "   # ", "   # "],
        '5' => ["#####", "#    ", "#### ", "    #", "    #", "#   #", " ### "],
        '6' => [" ### ", "#    ", "#    ", "#### ", "#   #", "#   #", " ### "],
        '7' => ["#####", "    #", "   # ", "  #  ", " #   ", " #   ", " #   "],
        '8' => [" ### ", "#   #", "#   #", " ### ", "#   #", "#   #", " ### "],
        '9' => [" ### ", "#   #", "#   #", " ####", "    #", "    #", " ### "],
        '-' => ["     ", "     ", "     ", " ### ", "     ", "     ", "     "],
        '(' => ["   # ", "  #  ", " #   ", " #   ", " #   ", "  #  ", "   # "],
        ')' => [" #   ", "  #  ", "   # ", "   # ", "   # ", "  #  ", " #   "],
        _ => ["     "; 7],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Through all questions as the page answers them, with a simulated card that has to be switched for the keyer;
    /// cancelled at the end, it is switched back.
    #[cfg(feature = "live")]
    #[test]
    fn asks_the_page() {
        let dir = std::env::temp_dir().join(format!("cn-setup-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = HashMap::from([("out".to_string(), dir.to_string_lossy().into_owned())]);
        for cancel in [false, true] {
            let mut src = Source::Sim { profile: "4dhd".into(), empty: false };
            let mut steps = vec![];
            let r = page_with(&mut src, &f, &mut |q| {
                if let Some(r) = q.get("result") {
                    assert_eq!((&r["switched"], &r["goal"], &r["checked"]), (&json!(true), &json!("synced"), &json!(true)), "{}", r);
                    assert_eq!(r["outputs"].as_array().unwrap().len(), 1);
                    assert!(r["outputs"][0]["decklink"].as_str().unwrap().ends_with(":1080p25:fillkey"), "{}", r);
                    return if cancel { Err("cancelled".into()) } else { Ok(json!({"me": "A", "feed": "keys"})) };
                }
                let step = q["step"].as_str().unwrap().to_string();
                if steps.last() != Some(&step) {
                    steps.push(step);
                }
                let pick = match q["prompt"].as_str().unwrap() {
                    "Format:" => q["items"].as_array().unwrap().iter().position(|i| i["label"] == "1080p25").unwrap() as u64,
                    _ => q["initial"].as_u64().unwrap(),
                };
                Ok(json!({"pick": pick}))
            });
            assert_eq!(steps.len(), 5, "{:?}", steps);
            if cancel {
                assert!(r.unwrap_err().contains("switched back"));
                assert_eq!(src.profile().as_deref(), Some("4dhd"));
            } else {
                assert_eq!(r.unwrap()["me"], "A");
                assert_eq!(src.profile().as_deref(), Some("2dfd"));
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The connector question as the terminal UI draws it.
    #[test]
    fn connector_screen_renders() {
        let labels = bracket_labels(true, 4);
        let pic = Pic { labels, duo2: true, below: vec!["DUO (3)".into(), "?".into(), String::new(), String::new()], current: Some(1) };
        let s = Screen {
            step: "Step 1 of 3: Connectors".into(),
            text: vec!["The test pattern is on air. Connector 2 of 4 from the left (labelled \"2\"):".into()],
            pic: Some(pic),
            prompt: "Its monitor shows:".into(),
            items: vec![item("DUO (1)", ""), item("DUO (2)", ""), item("nothing / no monitor here", "skip this connector")],
            initial: 1,
            arrows: true,
        };
        let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(84, 24)).unwrap();
        term.draw(|f| draw_screen(f, &s, 1, &[])).unwrap();
        let buf = term.backend().buffer().clone();
        let text: String = (0..buf.area.height)
            .map(|y| (0..buf.area.width).map(|x| buf[(x, y)].symbol().to_string()).collect::<String>() + "\n")
            .collect();
        println!("{}", text);
        assert!(text.contains("▲▲▲") && text.contains("▶ DUO (2)") && text.contains("←/→ connector"));
    }
}
