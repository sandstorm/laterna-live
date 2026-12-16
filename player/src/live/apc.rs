//! Akai APC Mini MK2 as the switcher's hardware surface (one device; it follows the active ME and switches it).
//!
//! The 8 × 8 pads, top to bottom (fixed: rows never move up when an ME has fewer keys), the columns the ME's
//! patches as the control page shows them, 8 per page:
//!   row 0   SEL (blue): the patch whose controls the faders move; a press on a pad of rows 1 to 4 selects it too
//!   row 1-2 KEY 1, KEY 2: arm / disarm the patch as that key (armed blinks); CUT or AUTO takes it
//!   row 3   PGM: straight on air
//!   row 4   PVW: cue
//!   row 7   the SEL patch's presets 1..8: a press recalls (on letting go), held 0.6 s or with Shift it stores
//! Round buttons, right from the top (the first five as on the control page): CUT, AUTO, (free), page forward, page
//! back, tap tempo, next ME, (free). Bottom, over the faders: that fader's value follows the beat (red) or is fixed; with
//! Shift the first two are KEY 1 AUTO and KEY 2 AUTO.
//! The page is the control page's too (pool.rs `page`). No FTB here: a stray press must not black out the show.
//! Faders 1..8: the SEL patch's first eight sliders (number controls with a range); the ninth: the ME's brightness.
//! A fader takes over only once it reaches the current value (pickup); the control page shows both.
//!
//! MIDI (as the old openrndr show used it): pads are notes 0..63 from the bottom left; a pad's LED is a note-on with
//! the colour as velocity (palette below) and the brightness / blink as the channel. The round buttons are notes
//! 0x64.. (bottom) and 0x70.. (right), LED velocity 0 off, 1 on, 2 blink; Shift is 0x7A. Faders are CC 0x30..0x38.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cables_core::content::ParamKind;
use midir::{MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};
use serde_json::{json, Value};

use super::bus::BusView;
use super::pool::{key_by_name, Entry, Pool, PRESETS};
use super::web::WebAct;
use super::Action;

/// the device's MIDI port names contain this (lower case)
const PORT: &str = "apc mini mk2";

/// pad rows from the top
const ROW_SEL: usize = 0;
const ROW_KEY: usize = 1;
const KEY_ROWS: usize = 2;
const ROW_PGM: usize = 3;
const ROW_PVW: usize = 4;
const ROW_PRESETS: usize = 7;

/// round buttons
const TRACK: u8 = 0x64;
const SCENE: u8 = 0x70;
const SHIFT: u8 = 0x7A;
const FADER: u8 = 0x30;
const FADERS: usize = 9;

/// pad colours (velocity) and brightness / blink (channel). Everything at full brightness (readable in daylight
/// and in the dark); a pad with nothing on shows grey, the states colour.
const GREY: u8 = 118; // #757575
const RED: u8 = 5;
const YELLOW: u8 = 13;
const GREEN: u8 = 21;
const BLUE: u8 = 45;
const FULL: u8 = 6; // 100 %
const BLINK: u8 = 14; // 1/4

/// a preset pad held this long stores, as on the page
const HOLD: Duration = Duration::from_millis(600);
/// a fader closer than this to the value takes over
const CATCH: f64 = 0.02;

/// What the page shows of the controller.
#[derive(Clone, Default)]
pub struct View {
    /// the connected device's port, None when none is
    pub device: Option<String>,
    pub me: String,
    pub page: usize,
    pub pages: usize,
    /// the SEL patch
    pub sel: Option<String>,
    pub faders: Vec<FaderView>,
}

#[derive(Clone)]
pub struct FaderView {
    pub label: String,
    /// the current value, 0..1 of its range
    pub value: f64,
    /// where the fader is, 0..1 (None: not moved since it connected)
    pub hw: Option<f64>,
    /// it moves the value
    pub caught: bool,
}

impl View {
    pub fn to_json(&self) -> Value {
        json!({
            "device": self.device, "me": self.me, "page": self.page + 1, "pages": self.pages, "sel": self.sel,
            "faders": self.faders.iter().map(|f| json!({"label": f.label, "value": f.value, "hw": f.hw, "caught": f.caught})).collect::<Vec<_>>(),
        })
    }
}

/// An ME as the controller sees it.
pub struct Bus {
    pub name: String,
    pub view: Arc<Mutex<BusView>>,
}

/// The running controller: stops (and darkens the device) when dropped.
pub struct Handle {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    pub view: Arc<Mutex<View>>,
}

impl Drop for Handle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Looks for the device (now and every two seconds) and runs it.
pub fn start(buses: Vec<Bus>, active: Arc<AtomicUsize>, pool: Arc<Pool>, acts: Sender<WebAct>, say: impl Fn(String) + Send + 'static) -> Handle {
    let stop = Arc::new(AtomicBool::new(false));
    let view = Arc::new(Mutex::new(View::default()));
    let mut s = Surface { buses, active, pool, acts, view: view.clone(), shift: false, held: None, stored: None, faders: Default::default(), bound: None, leds: HashMap::new() };
    let st = stop.clone();
    let thread = std::thread::Builder::new()
        .name("apc".into())
        .spawn(move || {
            let mut conn: Option<Conn> = None;
            let mut next_scan = Instant::now();
            while !st.load(Ordering::Relaxed) {
                if Instant::now() >= next_scan {
                    next_scan = Instant::now() + Duration::from_secs(2);
                    let present = port_names().into_iter().find(|n| n.to_lowercase().contains(PORT));
                    match (&conn, present) {
                        (None, Some(_)) => match Conn::open() {
                            Ok(c) => {
                                say(format!("controller: {}", c.name));
                                s.connected(&c.name);
                                conn = Some(c);
                            }
                            Err(e) => say(format!("controller: {}", e)),
                        },
                        (Some(c), None) => {
                            say(format!("controller gone: {}", c.name));
                            conn = None;
                            s.disconnected();
                        }
                        _ => {}
                    }
                }
                if let Some(c) = conn.as_mut() {
                    while let Ok(m) = c.rx.try_recv() {
                        s.midi(&m);
                    }
                    s.tick(c);
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            if let Some(mut c) = conn {
                s.all_off(&mut c);
            }
        })
        .expect("apc thread");
    Handle { stop, thread: Some(thread), view }
}

/// The MIDI input ports now (a fresh client: one made earlier may not see a device plugged in later).
fn port_names() -> Vec<String> {
    let Ok(m) = MidiInput::new("cables-native scan") else { return vec![] };
    m.ports().iter().filter_map(|p| m.port_name(p).ok()).collect()
}

struct Conn {
    name: String,
    _input: MidiInputConnection<()>,
    out: MidiOutputConnection,
    rx: Receiver<Vec<u8>>,
}

impl Conn {
    /// The device's control port (pads, buttons, faders), "… Control" where it has several.
    fn open() -> Result<Conn, String> {
        let pick = |names: Vec<String>| -> Option<usize> {
            let cands: Vec<usize> = (0..names.len()).filter(|&i| names[i].to_lowercase().contains(PORT)).collect();
            cands.iter().copied().find(|&i| names[i].to_lowercase().contains("control")).or(cands.first().copied())
        };
        let input = MidiInput::new("cables-native").map_err(|e| e.to_string())?;
        let ins = input.ports();
        let i = pick(ins.iter().map(|p| input.port_name(p).unwrap_or_default()).collect()).ok_or("no input port")?;
        let name = input.port_name(&ins[i]).unwrap_or_default();
        let output = MidiOutput::new("cables-native").map_err(|e| e.to_string())?;
        let outs = output.ports();
        let o = pick(outs.iter().map(|p| output.port_name(p).unwrap_or_default()).collect()).ok_or("no output port")?;
        let (tx, rx) = channel();
        let _input = input.connect(&ins[i], "cables-native-in", move |_, m, _| drop(tx.send(m.to_vec())), ()).map_err(|e| e.to_string())?;
        let out = output.connect(&outs[o], "cables-native-out").map_err(|e| e.to_string())?;
        Ok(Conn { name, _input, out, rx })
    }

    fn send(&mut self, m: &[u8]) {
        let _ = self.out.send(m);
    }
}

#[derive(Default, Clone, Copy)]
struct Fader {
    /// where it is, 0..1 (once moved)
    hw: Option<f64>,
    caught: bool,
    /// the value it last set (0..1) and when: a change from elsewhere lets go of it
    set: Option<(f64, Instant)>,
}

/// What the faders move: a number control of the SEL patch, or the ME's brightness.
#[derive(Clone)]
enum Target {
    Param { id: String, name: String, label: String, min: f64, max: f64, value: f64 },
    Brightness(f64),
}

impl Target {
    /// the current value, 0..1
    fn norm(&self) -> f64 {
        match self {
            Target::Param { min, max, value, .. } => ((value - min) / (max - min)).clamp(0.0, 1.0),
            Target::Brightness(b) => b.clamp(0.0, 1.0),
        }
    }
    fn label(&self) -> String {
        match self {
            Target::Param { label, .. } => label.clone(),
            Target::Brightness(_) => "brightness".into(),
        }
    }
}

/// One look at the active ME.
struct Snap {
    me: usize,
    me_name: String,
    view: BusView,
    entries: Arc<Vec<Entry>>,
    /// pool indexes of the columns (all pages)
    cols: Vec<usize>,
    layout: Value,
    /// the SEL patch (the pool's, shared with the page)
    sel: Option<String>,
}

impl Snap {
    fn keys(&self) -> usize {
        self.view.dsks.len()
    }
    /// a patch's button on a row ("pvw", "pgm", "dsk1"…) is shown on this ME (as the page decides it)
    fn visible(&self, row: &str, e: &Entry) -> bool {
        visible(&self.layout, &self.me_name, row, e)
    }
    fn sel_id(&self) -> Option<String> {
        self.sel.clone()
    }
}

/// The page's rule (control.html `visible`): the ME's setting, else "*", else by name (key- / lt- on the key rows,
/// the others on PVW / PGM); PGM follows PVW.
pub fn visible(layout: &Value, me: &str, row: &str, e: &Entry) -> bool {
    let row = if row == "pgm" { "pvw" } else { row };
    let own = layout["vis"][me][row][&e.id].as_bool();
    let all = layout["vis"]["*"][row][&e.id].as_bool();
    own.or(all).unwrap_or(if row.starts_with("dsk") { key_by_name(&e.name) } else { !key_by_name(&e.name) })
}

/// The columns, group by group as on the page: the layout's order first, the rest as the pool lists them; only patches
/// with a button on this ME.
fn columns(layout: &Value, me: &str, entries: &[Entry], keys: usize) -> Vec<usize> {
    let mut cols: Vec<usize> = layout["order"].as_array().into_iter().flatten().filter_map(|id| entries.iter().position(|e| Some(e.id.as_str()) == id.as_str())).collect();
    for i in 0..entries.len() {
        if !cols.contains(&i) {
            cols.push(i);
        }
    }
    cols.sort_by_key(|&i| entries[i].group);
    let rows: Vec<String> = std::iter::once("pvw".to_string()).chain((1..=keys).map(|k| format!("dsk{}", k))).collect();
    cols.into_iter().filter(|&i| rows.iter().any(|r| visible(layout, me, r, &entries[i]))).collect()
}

/// The note of the pad at (row from the top, column).
fn pad_note(row: usize, col: usize) -> u8 {
    ((7 - row) * 8 + col) as u8
}

fn pages(cols: usize) -> usize {
    cols.div_ceil(8).max(1)
}

struct Surface {
    buses: Vec<Bus>,
    active: Arc<AtomicUsize>,
    pool: Arc<Pool>,
    acts: Sender<WebAct>,
    view: Arc<Mutex<View>>,
    shift: bool,
    /// the preset pad held now: its column, the SEL patch and since when
    held: Option<(usize, String, Instant)>,
    /// the preset just stored: its pad lights up green
    stored: Option<(usize, Instant)>,
    faders: [Fader; FADERS],
    /// (ME, SEL patch) the faders were bound to: another lets go of them
    bound: Option<(usize, Option<String>)>,
    /// LED state sent, by note: (channel, velocity)
    leds: HashMap<u8, (u8, u8)>,
}

impl Surface {
    fn connected(&mut self, name: &str) {
        self.leds.clear();
        self.faders = Default::default();
        self.view.lock().unwrap().device = Some(name.to_string());
    }

    fn disconnected(&mut self) {
        self.leds.clear();
        self.shift = false;
        self.held = None;
        self.view.lock().unwrap().device = None;
    }

    fn snap(&self) -> Option<Snap> {
        if self.buses.is_empty() {
            return None;
        }
        let me = self.active.load(Ordering::Relaxed).min(self.buses.len() - 1);
        let view = self.buses[me].view.lock().unwrap().clone();
        let entries = self.pool.entries();
        let layout = self.pool.layout();
        let me_name = self.buses[me].name.clone();
        let cols = columns(&layout, &me_name, &entries, view.dsks.len());
        let sel = self.pool.sel().filter(|id| entries.iter().any(|e| &e.id == id));
        Some(Snap { me, me_name, view, entries, cols, layout, sel })
    }

    /// the fader targets of the SEL patch (up to 8) and the brightness
    fn targets(&self, s: &Snap) -> Vec<Option<Target>> {
        let mut t: Vec<Option<Target>> = vec![None; FADERS];
        if let Some(id) = s.sel_id() {
            let values = self.pool.values(&id);
            let ranged = self.pool.param_defs(&id).into_iter().filter_map(|p| match p.kind {
                ParamKind::Float { min: Some(min), max: Some(max) } if max > min => {
                    let value = values.get(&p.name).and_then(|v| v.as_f64()).or(p.default.as_f64()).unwrap_or(min);
                    Some(Target::Param { id: id.clone(), name: p.name, label: p.label, min, max, value })
                }
                _ => None,
            });
            for (k, x) in ranged.take(FADERS - 1).enumerate() {
                t[k] = Some(x);
            }
        }
        t[FADERS - 1] = Some(Target::Brightness(s.view.brightness));
        t
    }

    fn act(&self, me: usize, a: Action, id: Option<String>) {
        let _ = self.acts.send((Some(me), a, id));
    }

    fn midi(&mut self, m: &[u8]) {
        let (Some(&status), Some(&d1), Some(&d2)) = (m.first(), m.get(1), m.get(2)) else { return };
        match status & 0xF0 {
            0x90 if d2 > 0 => self.press(d1),
            0x90 | 0x80 => self.release(d1),
            0xB0 if (FADER..FADER + FADERS as u8).contains(&d1) => self.fader((d1 - FADER) as usize, d2 as f64 / 127.0),
            _ => {}
        }
    }

    fn release(&mut self, note: u8) {
        if note == SHIFT {
            self.shift = false;
        }
        // let go before it stored: recall
        if let Some((col, id, _)) = self.held.take_if(|h| pad_note(ROW_PRESETS, h.0) == note) {
            if self.pool.presets(&id)[col] {
                self.pool.recall_preset(&id, col + 1);
            }
        }
    }

    /// The page shown, of `cols` columns.
    fn page(&self, cols: usize) -> usize {
        self.pool.page().min(pages(cols) - 1)
    }

    fn press(&mut self, note: u8) {
        let Some(s) = self.snap() else { return };
        let me = s.me;
        match note {
            SHIFT => self.shift = true,
            0..=63 => self.pad(&s, 7 - note as usize / 8, note as usize % 8),
            n if n == SCENE => self.act(me, Action::Cut, None),
            n if n == SCENE + 1 => self.act(me, Action::Auto, None),
            n if (TRACK..TRACK + 8).contains(&n) => {
                let k = (n - TRACK) as usize;
                if self.shift {
                    if k < s.keys() {
                        self.act(me, Action::DskAuto(k), None);
                    }
                } else if let Some(Target::Param { id, name, .. }) = &self.targets(&s)[k] {
                    self.pool.toggle_anim(id, name);
                }
            }
            n if n == SCENE + 5 => self.pool.beat.tap(),
            n if n == SCENE + 6 => {
                let _ = self.acts.send((None, Action::NextBus, None));
            }
            n if n == SCENE + 4 => self.pool.set_page(self.page(s.cols.len()).saturating_sub(1)),
            n if n == SCENE + 3 => self.pool.set_page((self.page(s.cols.len()) + 1).min(pages(s.cols.len()) - 1)),
            _ => {}
        }
    }

    fn store(&mut self, id: &str, col: usize) {
        self.pool.store_preset(id, col + 1);
        self.stored = Some((col, Instant::now()));
    }

    /// A preset pad held long enough stores.
    fn held(&mut self) {
        if let Some((col, id, _)) = self.held.take_if(|h| h.2.elapsed() >= HOLD) {
            self.store(&id, col);
        }
    }

    fn pad(&mut self, s: &Snap, row: usize, col: usize) {
        if row == ROW_PRESETS {
            if let Some(id) = s.sel_id() {
                if self.shift {
                    self.store(&id, col);
                } else {
                    self.held = Some((col, id, Instant::now()));
                }
            }
            return;
        }
        let Some(&i) = s.cols.get(self.page(s.cols.len()) * 8 + col) else { return };
        let e = &s.entries[i];
        let id = Some(e.id.clone());
        // switching selects, as on the page
        let select = || self.pool.set_sel(id.clone());
        match row {
            // SEL: the shared one (the page's strip follows); again: none
            ROW_SEL => self.pool.set_sel(if s.sel == id { None } else { id }),
            r if (ROW_KEY..ROW_KEY + KEY_ROWS).contains(&r) => {
                let k = r - ROW_KEY;
                if k < s.keys() && s.visible(&format!("dsk{}", k + 1), e) {
                    select();
                    self.act(s.me, Action::DskArm(k, i), id);
                }
            }
            ROW_PGM if s.visible("pgm", e) => {
                select();
                self.act(s.me, Action::Program(i), id)
            }
            ROW_PVW if s.visible("pvw", e) => {
                select();
                self.act(s.me, Action::CueIndex(i), id)
            }
            _ => {}
        }
    }

    fn fader(&mut self, k: usize, hw: f64) {
        let Some(s) = self.snap() else { return };
        self.rebind(&s);
        let targets = self.targets(&s);
        let f = &mut self.faders[k];
        let Some(t) = &targets[k] else {
            f.hw = Some(hw);
            return;
        };
        let v = t.norm();
        // set from elsewhere since (the page, a preset): pick it up again (the ME's brightness arrives a frame late)
        if f.caught && f.set.is_some_and(|(x, t)| (x - v).abs() > CATCH && t.elapsed() > Duration::from_millis(300)) {
            f.caught = false;
        }
        if !f.caught {
            let crossed = f.hw.is_some_and(|p| (p - v).signum() != (hw - v).signum());
            f.caught = crossed || (hw - v).abs() <= CATCH;
        }
        f.hw = Some(hw);
        if !f.caught {
            return;
        }
        f.set = Some((hw, Instant::now()));
        match t {
            Target::Param { id, name, min, max, .. } => self.pool.set_param(id, name, json!(min + hw * (max - min))),
            Target::Brightness(_) => self.act(s.me, Action::Brightness(hw as f32), None),
        }
    }

    /// Another ME or SEL patch: the faders let go (they are somewhere else than the new values).
    fn rebind(&mut self, s: &Snap) {
        let now = Some((s.me, s.sel_id()));
        if self.bound != now {
            let me_changed = self.bound.as_ref().map(|b| b.0) != Some(s.me);
            for (k, f) in self.faders.iter_mut().enumerate() {
                if k < FADERS - 1 || me_changed {
                    f.caught = false;
                    f.set = None;
                }
            }
            self.bound = now;
        }
    }

    fn tick(&mut self, c: &mut Conn) {
        self.held();
        let Some(s) = self.snap() else { return };
        let (page, pages) = (self.page(s.cols.len()), pages(s.cols.len()));
        self.rebind(&s);
        let targets = self.targets(&s);
        {
            let mut v = self.view.lock().unwrap();
            v.me = s.me_name.clone();
            v.page = page;
            v.pages = pages;
            v.sel = s.sel_id();
            v.faders = targets
                .iter()
                .zip(&self.faders)
                .map(|(t, f)| match t {
                    Some(t) => FaderView { label: t.label(), value: t.norm(), hw: f.hw, caught: f.caught },
                    None => FaderView { label: String::new(), value: 0.0, hw: f.hw, caught: false },
                })
                .collect();
        }
        for (note, (ch, vel)) in self.leds_of(&s) {
            if self.leds.get(&note) != Some(&(ch, vel)) {
                c.send(&[0x90 | ch, note, vel]);
                self.leds.insert(note, (ch, vel));
            }
        }
    }

    /// Every LED: (note, (channel, velocity)).
    fn leds_of(&self, s: &Snap) -> Vec<(u8, (u8, u8))> {
        let mut out = vec![];
        let v = &s.view;
        let (page, pages) = (self.page(s.cols.len()), pages(s.cols.len()));
        let presets = s.sel_id().map(|id| self.pool.presets(&id)).unwrap_or([false; PRESETS]);
        for row in 0..8 {
            for col in 0..8 {
                let note = pad_note(row, col);
                let e = s.cols.get(page * 8 + col).map(|&i| (i, &s.entries[i]));
                let led = match (row, e) {
                    (ROW_PRESETS, _) => {
                        if self.stored.is_some_and(|(c, t)| c == col && t.elapsed() < Duration::from_millis(700)) {
                            (FULL, GREEN)
                        } else if self.held.as_ref().is_some_and(|h| h.0 == col) {
                            (FULL, YELLOW)
                        } else if s.sel_id().is_some() && presets[col] {
                            (FULL, BLUE)
                        } else {
                            (0, 0)
                        }
                    }
                    (_, None) => (0, 0),
                    (ROW_SEL, Some((_, e))) => (FULL, if s.sel.as_deref() == Some(e.id.as_str()) { BLUE } else { GREY }),
                    (r, Some((_, e))) if (ROW_KEY..ROW_KEY + KEY_ROWS).contains(&r) => {
                        let k = r - ROW_KEY;
                        match v.dsks.get(k) {
                            Some(d) if s.visible(&format!("dsk{}", k + 1), e) => {
                                let mine = d.src.as_deref() == Some(e.id.as_str());
                                let air = mine && (d.on || d.level > 0.0);
                                match (mine, air, d.tie) {
                                    (true, _, true) => (BLINK, if air { RED } else { YELLOW }),
                                    (true, true, false) => (FULL, RED),
                                    (true, false, false) => (FULL, YELLOW),
                                    _ => (FULL, GREY),
                                }
                            }
                            _ => (0, 0),
                        }
                    }
                    (ROW_PGM, Some((_, e))) if s.visible("pgm", e) => (FULL, if v.pgm.as_ref().is_some_and(|p| p.0 == e.id) { RED } else { GREY }),
                    (ROW_PVW, Some((_, e))) if s.visible("pvw", e) => (FULL, if v.pvw.as_ref().is_some_and(|p| p.0 == e.id) { GREEN } else { GREY }),
                    _ => (0, 0),
                };
                out.push((note, led));
            }
        }
        let btn = |on: bool, blink: bool| (0, if blink { 2 } else if on { 1 } else { 0 });
        let dsk = |k: usize| v.dsks.get(k).map(|d| btn(d.on || d.level > 0.0, d.tie)).unwrap_or((0, 0));
        let (back, on) = (btn(page > 0, false), btn(page + 1 < pages, false));
        out.extend([
            (SCENE, btn(v.pvw.is_some(), false)),
            (SCENE + 1, btn(v.pvw.is_some(), v.mix.is_some())),
            (SCENE + 2, (0, 0)),
            (SCENE + 3, on),
            (SCENE + 4, back),
            // lit on the beat
            (SCENE + 5, btn(self.pool.beat.now(self.pool.beat.time()).beat.is_some_and(|b| b.rem_euclid(1.0) < 0.3), false)),
            (SCENE + 6, btn(self.buses.len() > 1, false)),
            (SCENE + 7, (0, 0)),
        ]);
        let follows = s.sel_id().map(|id| self.pool.anims(&id)).unwrap_or_default();
        for (k, t) in self.targets(s).iter().take(8).enumerate() {
            let led = match t {
                _ if self.shift => dsk(k),
                Some(Target::Param { name, .. }) => btn(follows.contains_key(name), false),
                _ => (0, 0),
            };
            out.push((TRACK + k as u8, led));
        }
        out
    }

    fn all_off(&mut self, c: &mut Conn) {
        for note in (0..64).chain(TRACK..TRACK + 8).chain(SCENE..SCENE + 8) {
            c.send(&[0x90, note, 0]);
        }
        self.leds.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn entry(id: &str) -> Entry {
        Entry { id: id.into(), name: id.rsplit('/').next().unwrap().into(), group: 0, patch: PathBuf::new() }
    }

    /// Columns as the page shows them: the layout's order first, scenes on PVW / PGM, keys by name on the key rows,
    /// hidden ones left out; a patch hidden on this ME but shown on "*" follows the ME's setting.
    #[test]
    fn columns_follow_the_layout() {
        let es = vec![entry("g/01-a"), entry("g/02-key-logo"), entry("g/03-b"), entry("g/04-c")];
        let layout = json!({"order": ["g/03-b"], "vis": {"LED": {"pvw": {"g/04-c": false}}, "*": {"pvw": {"g/01-a": false}}}});
        assert_eq!(columns(&layout, "LED", &es, 2), vec![2, 1], "03-b first; 01-a hidden on *, 04-c on LED; the key on its rows");
        assert_eq!(columns(&layout, "LED", &es, 0), vec![2], "no key rows: the key has no button");
        assert_eq!(columns(&layout, "STAGE", &es, 0), vec![2, 3]);
        assert!(visible(&layout, "STAGE", "pgm", &es[3]), "PGM follows PVW");
        let mut two = vec![entry("b/x"), entry("a/y"), entry("b/z")];
        (two[0].group, two[2].group) = (1, 1);
        assert_eq!(columns(&json!({"order": ["b/z"]}), "LED", &two, 0), vec![1, 2, 0], "group by group, as on the page");
    }

    /// A surface on a pool of two shaders (each with a "level" slider), one ME with two key layers.
    fn surface(tag: &str) -> (Surface, std::sync::mpsc::Receiver<WebAct>, Arc<Mutex<BusView>>, PathBuf) {
        let root = std::env::temp_dir().join(format!("cn-apc-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for n in ["a", "b"] {
            std::fs::create_dir_all(root.join("sh").join(n)).unwrap();
            std::fs::write(root.join("sh").join(n).join("x.fs"), r#"/*{"ISFVSN": "2", "INPUTS": [{"NAME": "level", "TYPE": "float", "DEFAULT": 0.0, "MIN": 0.0, "MAX": 2.0}]}*/
void main() { gl_FragColor = vec4(level); }"#).unwrap();
        }
        let groups = vec![super::super::pool::Group { name: "sh".into(), folder: root.join("sh"), restart: None }];
        let pool = Arc::new(Pool::new(root.clone(), groups, false, &[]).unwrap());
        let view = Arc::new(Mutex::new(BusView { brightness: 1.0, dsks: vec![Default::default(), Default::default()], ..Default::default() }));
        let (tx, rx) = channel();
        let s = Surface {
            buses: vec![Bus { name: "LED".into(), view: view.clone() }],
            active: Arc::new(AtomicUsize::new(0)),
            pool,
            acts: tx,
            view: Default::default(),
            shift: false,
            held: None,
            stored: None,
            faders: Default::default(),
            bound: None,
            leds: HashMap::new(),
        };
        (s, rx, view, root)
    }

    use super::pad_note as pad;

    #[test]
    fn pads_and_buttons_act() {
        let (mut s, rx, _, root) = surface("pads");
        let ids: Vec<String> = s.pool.entries().iter().map(|e| e.id.clone()).collect();
        s.midi(&[0x90, pad(ROW_PGM, 1), 127]);
        assert_eq!(rx.try_recv().unwrap(), (Some(0), Action::Program(1), Some(ids[1].clone())));
        assert_eq!(s.pool.sel().as_deref(), Some(ids[1].as_str()), "switching selects");
        s.midi(&[0x90, pad(ROW_PVW, 0), 127]);
        assert_eq!(rx.try_recv().unwrap().1, Action::CueIndex(0));
        s.midi(&[0x90, pad(ROW_SEL, 1), 127]);
        assert_eq!(s.pool.sel().as_deref(), Some(ids[1].as_str()), "SEL is the shared one");
        s.midi(&[0x90, pad(ROW_SEL, 1), 127]);
        assert_eq!(s.pool.sel(), None, "again: none");
        s.pool.set_sel(Some(ids[0].clone()));
        s.midi(&[0x90, pad(ROW_PGM, 5), 127]);
        assert!(rx.try_recv().is_err(), "an empty column does nothing");
        s.midi(&[0x90, pad(ROW_KEY, 0), 127]);
        assert!(rx.try_recv().is_err(), "a scene has no button on the key rows");
        s.midi(&[0x90, SCENE, 127]);
        assert_eq!(rx.try_recv().unwrap().1, Action::Cut);
        // the buttons over the faders: the beat for that value, with Shift the keys
        s.midi(&[0x90, TRACK, 127]);
        assert!(rx.try_recv().is_err());
        assert_eq!(s.pool.anims(&ids[0]).len(), 1);
        s.midi(&[0x90, TRACK, 127]);
        assert!(s.pool.anims(&ids[0]).is_empty());
        s.midi(&[0x90, SHIFT, 127]);
        s.midi(&[0x90, TRACK + 1, 127]);
        s.midi(&[0x80, SHIFT, 0]);
        assert_eq!(rx.try_recv().unwrap().1, Action::DskAuto(1));
        // one page of two patches: no other to turn to
        s.midi(&[0x90, SCENE + 2, 127]);
        s.midi(&[0x90, SCENE + 3, 127]);
        assert!(rx.try_recv().is_err(), "the third is free");
        assert_eq!(s.pool.page(), 0);
        // presets of the SEL patch (pool entry 0): Shift + pad stores, pad recalls
        s.midi(&[0x90, SHIFT, 127]);
        s.midi(&[0x90, pad(ROW_PRESETS, 2), 127]);
        s.midi(&[0x80, SHIFT, 0]);
        assert!(s.pool.presets(&ids[0])[2]);
        // held: stores too; let go early: recalls
        s.midi(&[0x90, pad(ROW_PRESETS, 4), 127]);
        s.held();
        assert!(!s.pool.presets(&ids[0])[4], "not yet");
        s.held.as_mut().unwrap().2 -= HOLD;
        s.held();
        s.midi(&[0x80, pad(ROW_PRESETS, 4), 0]);
        assert!(s.pool.presets(&ids[0])[4]);
        s.pool.set_param(&ids[0], "level", json!(1.5));
        s.midi(&[0x90, pad(ROW_PRESETS, 4), 127]);
        assert_eq!(s.pool.values(&ids[0])["level"], json!(1.5), "on letting go");
        s.midi(&[0x90, pad(ROW_PRESETS, 4), 0]);
        assert_ne!(s.pool.values(&ids[0]).get("level"), Some(&json!(1.5)), "recalled");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A fader takes over once it reaches the value; then it sets it. Another SEL patch lets go of it.
    #[test]
    fn faders_pick_up() {
        let (mut s, rx, _view, root) = surface("faders");
        let id = s.pool.entries()[0].id.clone();
        s.pool.set_sel(Some(id.clone()));
        let level = |s: &Surface| s.pool.values(&id).get("level").and_then(|v| v.as_f64());
        // level is 0 (of 0..2): the fader at the top does nothing
        s.midi(&[0xB0, FADER, 127]);
        assert_eq!(level(&s), None);
        s.midi(&[0xB0, FADER, 64]);
        assert_eq!(level(&s), None, "not there yet");
        s.midi(&[0xB0, FADER, 0]);
        assert_eq!(level(&s), Some(0.0), "crossed the value: caught");
        s.midi(&[0xB0, FADER, 127]);
        assert_eq!(level(&s), Some(2.0), "the range");
        // the master fader: the ME's brightness (1.0), caught at the top
        s.midi(&[0xB0, FADER + 8, 30]);
        assert!(rx.try_recv().is_err());
        s.midi(&[0xB0, FADER + 8, 127]);
        assert_eq!(rx.try_recv().unwrap().1, Action::Brightness(1.0));
        // another SEL patch: fader 1 lets go, the master stays
        s.pool.set_sel(Some(s.pool.entries()[1].id.clone()));
        s.midi(&[0xB0, FADER, 100]);
        assert!(s.pool.values(&s.pool.entries()[1].id).is_empty(), "let go");
        s.midi(&[0xB0, FADER + 8, 100]);
        assert!(rx.try_recv().is_ok(), "the brightness fader still holds");
        let _ = std::fs::remove_dir_all(&root);
    }
}
