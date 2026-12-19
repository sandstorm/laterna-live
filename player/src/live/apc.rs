//! Akai APC Mini MK2 as the switcher's hardware surface (one device; it follows the active ME and switches it).
//!
//! The 8 × 8 pads, top to bottom (fixed: rows never move up when an ME has fewer keys), the columns the ME's
//! patches as the control page shows them (the first 8 of the layer):
//!   row 0   the layer (laterna_core::layers): which patches the columns are
//!   row 1   SEL (blue): the patch whose controls the faders move; a press on a pad of rows 2 to 5 selects it too
//!   row 2-3 KEY 1, KEY 2: arm / disarm the patch as that key (armed blinks); CUT or AUTO takes it
//!   row 4   PGM: straight on air
//!   row 5   PVW: cue
//!   row 6-7 the SEL patch's presets 1..7 and 8..14: a press recalls (on letting go), held 0.6 s or with Shift it stores; the last
//!           pads of these rows: the randomizer, and below it reset (the patch's defaults)
//! Round buttons, right from the top: ME 1, ME 2, two free, CUT beside the PGM row, AUTO beside PVW (as on the control
//! page), (free), tap tempo (away from AUTO). Bottom, over the faders: that fader's value is fixed (dark), follows the beat (red) or the sound (blinks; the bass, unless set
//! otherwise), one after the other; with Shift the first two
//! are KEY 1 AUTO and KEY 2 AUTO. No FTB here: a stray press must not black out the show.
//! Faders 1..8: the SEL patch's first eight sliders (numbers with a range and colours, whose hue they turn: hue.rs); the ninth: the ME's brightness.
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

use laterna_content::ParamKind;
use midir::{MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};
use serde_json::{json, Value};

use super::me::MeView;
use laterna_core::catalog::Scene;
use laterna_core::layers::{layers, Slots};
use laterna_core::show_state::{ShowState, PRESETS};
use super::show::Show;
use super::web::WebAct;
use super::Action;

/// the device's MIDI port names contain this (lower case)
const PORT: &str = "apc mini mk2";

/// pad rows from the top
const ROW_LAYER: usize = 0;
const ROW_SEL: usize = 1;
const ROW_KEY: usize = 2;
const KEY_ROWS: usize = 2;
const ROW_PGM: usize = 4;
const ROW_PVW: usize = 5;
const ROW_PRESETS: usize = 6;
/// presets in each of the two rows; after them the randomizer, below it reset
const PRESET_COLS: usize = 7;

/// round buttons
const TRACK: u8 = 0x64;
const SCENE: u8 = 0x70;
/// the first of them: the MEs
const MES: u8 = 2;
/// beside their rows
const CUT: u8 = SCENE + ROW_PGM as u8;
const AUTO: u8 = SCENE + ROW_PVW as u8;
const TAP: u8 = SCENE + 7;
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
const PURPLE: u8 = 53;
const ORANGE: u8 = 9;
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
    pub layer: usize,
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
            "device": self.device, "me": self.me, "layer": self.layer + 1, "sel": self.sel,
            "faders": self.faders.iter().map(|f| json!({"label": f.label, "value": f.value, "hw": f.hw, "caught": f.caught})).collect::<Vec<_>>(),
        })
    }
}

/// An ME as the controller sees it.
pub struct Me {
    pub name: String,
    pub view: Arc<Mutex<MeView>>,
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
pub fn start(mes: Vec<Me>, active: Arc<AtomicUsize>, show: Show, acts: Sender<WebAct>, say: impl Fn(String) + Send + 'static) -> Handle {
    let stop = Arc::new(AtomicBool::new(false));
    let view = Arc::new(Mutex::new(View::default()));
    let mut s = Surface { mes, active, show, acts, view: view.clone(), shift: false, held: None, stored: None, faders: Default::default(), bound: None, leds: HashMap::new() };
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
    let Ok(m) = MidiInput::new("laterna scan") else { return vec![] };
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
        let input = MidiInput::new("laterna").map_err(|e| e.to_string())?;
        let ins = input.ports();
        let i = pick(ins.iter().map(|p| input.port_name(p).unwrap_or_default()).collect()).ok_or("no input port")?;
        let name = input.port_name(&ins[i]).unwrap_or_default();
        let output = MidiOutput::new("laterna").map_err(|e| e.to_string())?;
        let outs = output.ports();
        let o = pick(outs.iter().map(|p| output.port_name(p).unwrap_or_default()).collect()).ok_or("no output port")?;
        let (tx, rx) = channel();
        let _input = input.connect(&ins[i], "laterna-in", move |_, m, _| drop(tx.send(m.to_vec())), ()).map_err(|e| e.to_string())?;
        let out = output.connect(&outs[o], "laterna-out").map_err(|e| e.to_string())?;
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

/// What the faders move: a number or a colour's hue of the SEL patch, or the ME's brightness.
#[derive(Clone)]
enum Target {
    Param { id: String, name: String, label: String, min: f64, max: f64, value: f64 },
    Hue { id: String, name: String, label: String, pos: f64 },
    Brightness(f64),
}

impl Target {
    /// the current value, 0..1
    fn norm(&self) -> f64 {
        match self {
            Target::Param { min, max, value, .. } => ((value - min) / (max - min)).clamp(0.0, 1.0),
            Target::Hue { pos, .. } => *pos,
            Target::Brightness(b) => b.clamp(0.0, 1.0),
        }
    }
    fn label(&self) -> String {
        match self {
            Target::Param { label, .. } | Target::Hue { label, .. } => label.clone(),
            Target::Brightness(_) => "brightness".into(),
        }
    }
}

/// One look at the active ME.
struct Snapshot {
    me: usize,
    me_name: String,
    view: MeView,
    entries: Arc<Vec<Scene>>,
    layers: Slots,
    /// the one shown
    layer: usize,
    state: ShowState,
    /// the SEL scene (shared with the page)
    sel: Option<String>,
}

impl Snapshot {
    /// the patch in a column of the layer shown
    fn at(&self, col: usize) -> Option<usize> {
        *self.layers[self.layer].get(col)?
    }
    fn keys(&self) -> usize {
        self.view.keys.len()
    }
    /// a patch's button on a row ("pvw", "pgm", "dsk1"…) is shown on this ME (as the page decides it)
    fn visible(&self, row: &str, e: &Scene) -> bool {
        self.state.visible(&self.me_name, row, e)
    }
    fn sel_id(&self) -> Option<String> {
        self.sel.clone()
    }
}

/// The note of the pad at (row from the top, column).
fn pad_note(row: usize, col: usize) -> u8 {
    ((7 - row) * 8 + col) as u8
}

/// The pad of a preset slot (0..).
fn preset_note(slot: usize) -> u8 {
    pad_note(ROW_PRESETS + slot / PRESET_COLS, slot % PRESET_COLS)
}

struct Surface {
    mes: Vec<Me>,
    active: Arc<AtomicUsize>,
    show: Show,
    acts: Sender<WebAct>,
    view: Arc<Mutex<View>>,
    shift: bool,
    /// the preset pad held now: its slot (0..), the SEL patch and since when
    held: Option<(usize, String, Instant)>,
    /// the preset just stored (its slot): its pad lights up green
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

    fn snapshot(&self) -> Option<Snapshot> {
        if self.mes.is_empty() {
            return None;
        }
        let me = self.active.load(Ordering::Relaxed).min(self.mes.len() - 1);
        let view = self.mes[me].view.lock().unwrap().clone();
        let entries = self.show.catalog.scenes();
        let state = self.show.state.read(|s| s.clone());
        let me_name = self.mes[me].name.clone();
        let layers = layers(&state, &me_name, &entries, view.keys.len());
        let layer = self.show.state.layer(&me_name);
        let sel = state.sel.clone().filter(|id| entries.iter().any(|e| &e.id == id));
        Some(Snapshot { me, me_name, view, entries, layers, layer, state, sel })
    }

    /// the fader targets of the SEL patch (up to 8) and the brightness
    fn targets(&self, s: &Snapshot) -> Vec<Option<Target>> {
        let mut t: Vec<Option<Target>> = vec![None; FADERS];
        if let Some(id) = s.sel_id() {
            let (values, hues) = (self.show.state.values(&id), self.show.controls.hues(&id));
            let ranged = self.show.controls.param_defs(&id).into_iter().filter_map(|p| match p.kind {
                ParamKind::Float { min: Some(min), max: Some(max) } if max > min => {
                    let value = values.get(&p.name).and_then(|v| v.as_f64()).or(p.default.as_f64()).unwrap_or(min);
                    Some(Target::Param { id: id.clone(), name: p.name, label: p.label, min, max, value })
                }
                ParamKind::Color => hues.get(&p.name).and_then(|h| h.as_f64()).map(|pos| Target::Hue { id: id.clone(), name: p.name, label: p.label, pos }),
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
        if let Some((slot, id, _)) = self.held.take_if(|h| preset_note(h.0) == note) {
            if self.show.state.presets(&id)[slot] {
                self.show.controls.recall_preset(&id, slot + 1);
            }
        }
    }

    fn press(&mut self, note: u8) {
        let Some(s) = self.snapshot() else { return };
        let me = s.me;
        match note {
            SHIFT => self.shift = true,
            0..=63 => self.pad(&s, 7 - note as usize / 8, note as usize % 8),
            n if n == CUT => self.act(me, Action::Cut, None),
            n if n == AUTO => self.act(me, Action::Auto, None),
            n if n == TAP => self.show.beat.tap(),
            n if (SCENE..SCENE + MES).contains(&n) => {
                let k = (n - SCENE) as usize;
                if k < self.mes.len() {
                    let _ = self.acts.send((None, Action::SelectMe(k), None));
                }
            }
            n if (TRACK..TRACK + 8).contains(&n) => {
                let k = (n - TRACK) as usize;
                if self.shift {
                    if k < s.keys() {
                        self.act(me, Action::KeyAuto(k), None);
                    }
                } else if let Some(Target::Param { id, name, .. } | Target::Hue { id, name, .. }) = &self.targets(&s)[k] {
                    self.show.controls.next_anim(id, name);
                }
            }
            _ => {}
        }
    }

    fn store(&mut self, id: &str, slot: usize) {
        self.show.controls.store_preset(id, slot + 1);
        self.stored = Some((slot, Instant::now()));
    }

    /// A preset pad held long enough stores.
    fn held(&mut self) {
        if let Some((slot, id, _)) = self.held.take_if(|h| h.2.elapsed() >= HOLD) {
            self.store(&id, slot);
        }
    }

    fn pad(&mut self, s: &Snapshot, row: usize, col: usize) {
        if row >= ROW_PRESETS {
            if let Some(id) = s.sel_id() {
                let slot = (row - ROW_PRESETS) * PRESET_COLS + col;
                if col == PRESET_COLS {
                    if row == ROW_PRESETS { self.show.controls.randomize(&id) } else { self.show.controls.reset(&id) }
                } else if self.shift {
                    self.store(&id, slot);
                } else {
                    self.held = Some((slot, id, Instant::now()));
                }
            }
            return;
        }
        if row == ROW_LAYER {
            return self.show.state.set_layer(&s.me_name, col);
        }
        let Some(i) = s.at(col) else { return };
        let e = &s.entries[i];
        let id = Some(e.id.clone());
        // switching selects, as on the page
        let select = || self.show.state.set_sel(id.clone());
        match row {
            // SEL: the shared one (the page's strip follows); again: none
            ROW_SEL => self.show.state.set_sel(if s.sel == id { None } else { id }),
            r if (ROW_KEY..ROW_KEY + KEY_ROWS).contains(&r) => {
                let k = r - ROW_KEY;
                if k < s.keys() && s.visible(&format!("dsk{}", k + 1), e) {
                    select();
                    self.act(s.me, Action::KeyArm(k, i), id);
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
        let Some(s) = self.snapshot() else { return };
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
            Target::Param { id, name, min, max, .. } => self.show.controls.set_param(id, name, json!(min + hw * (max - min))),
            Target::Hue { id, name, .. } => self.show.controls.set_hue(id, name, hw),
            Target::Brightness(_) => self.act(s.me, Action::Brightness(hw as f32), None),
        }
    }

    /// Another ME or SEL patch: the faders let go (they are somewhere else than the new values).
    fn rebind(&mut self, s: &Snapshot) {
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
        let Some(s) = self.snapshot() else { return };
        self.rebind(&s);
        let targets = self.targets(&s);
        {
            let mut v = self.view.lock().unwrap();
            v.me = s.me_name.clone();
            v.layer = s.layer;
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
    fn leds_of(&self, s: &Snapshot) -> Vec<(u8, (u8, u8))> {
        let mut out = vec![];
        let v = &s.view;
        let presets = s.sel_id().map(|id| self.show.state.presets(&id)).unwrap_or([false; PRESETS]);
        for row in 0..8 {
            for col in 0..8 {
                let note = pad_note(row, col);
                let e = s.at(col).map(|i| (i, &s.entries[i]));
                let led = match (row, e) {
                    (ROW_PRESETS.., _) if col == PRESET_COLS => match s.sel_id() {
                        Some(_) => (FULL, if row == ROW_PRESETS { PURPLE } else { ORANGE }),
                        None => (0, 0),
                    },
                    (ROW_PRESETS.., _) => {
                        let slot = (row - ROW_PRESETS) * PRESET_COLS + col;
                        if self.stored.is_some_and(|(c, t)| c == slot && t.elapsed() < Duration::from_millis(700)) {
                            (FULL, GREEN)
                        } else if self.held.as_ref().is_some_and(|h| h.0 == slot) {
                            (FULL, YELLOW)
                        } else if s.sel_id().is_some() && presets[slot] {
                            (FULL, BLUE)
                        } else {
                            (0, 0)
                        }
                    }
                    (ROW_LAYER, _) if s.layer == col => (FULL, YELLOW),
                    (ROW_LAYER, _) => (if s.layers[col].iter().any(|c| c.is_some()) { FULL } else { 0 }, if s.layers[col].iter().any(|c| c.is_some()) { GREY } else { 0 }),
                    (_, None) => (0, 0),
                    (ROW_SEL, Some((_, e))) => (FULL, if s.sel.as_deref() == Some(e.id.as_str()) { BLUE } else { GREY }),
                    (r, Some((_, e))) if (ROW_KEY..ROW_KEY + KEY_ROWS).contains(&r) => {
                        let k = r - ROW_KEY;
                        match v.keys.get(k) {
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
        let key = |k: usize| v.keys.get(k).map(|d| btn(d.on || d.level > 0.0, d.tie)).unwrap_or((0, 0));
        out.extend([
            (CUT, btn(v.pvw.is_some(), false)),
            (AUTO, btn(v.pvw.is_some(), v.mix.is_some())),
            // lit on the beat
            (TAP, btn(self.show.beat.now(self.show.beat.time()).beat.is_some_and(|b| b.rem_euclid(1.0) < 0.3), false)),
        ]);
        out.extend((0..MES).map(|k| (SCENE + k, btn(k as usize == s.me, false))));
        out.extend((SCENE + MES..SCENE + 8).filter(|n| ![CUT, AUTO, TAP].contains(n)).map(|n| (n, (0, 0))));
        let follows = s.sel_id().map(|id| self.show.state.follows(&id)).unwrap_or_default();
        for (k, t) in self.targets(s).iter().take(8).enumerate() {
            let led = match t {
                _ if self.shift => key(k),
                Some(Target::Param { name, .. } | Target::Hue { name, .. }) => btn(follows.contains_key(name), follows.get(name).is_some_and(|a| a["mode"] == "audio")),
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
pub mod tests {
    use super::*;
    use std::path::PathBuf;

    pub fn entry(id: &str) -> Scene {
        Scene { id: id.into(), name: id.rsplit('/').next().unwrap().into(), group: 0, file: PathBuf::new() }
    }

    /// A surface on a show of two shaders (each with a "level" slider), one ME with two key layers.
    fn surface(tag: &str) -> (Surface, std::sync::mpsc::Receiver<WebAct>, Arc<Mutex<MeView>>, PathBuf) {
        let root = std::env::temp_dir().join(format!("cn-apc-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for n in ["a", "b"] {
            std::fs::create_dir_all(root.join("sh").join(n)).unwrap();
            std::fs::write(root.join("sh").join(n).join("x.fs"), r#"/*{"ISFVSN": "2", "INPUTS": [{"NAME": "level", "TYPE": "float", "DEFAULT": 0.0, "MIN": 0.0, "MAX": 2.0}, {"NAME": "tint", "TYPE": "color", "DEFAULT": [0, 1, 0, 1]}]}*/
void main() { gl_FragColor = vec4(level); }"#).unwrap();
        }
        let groups = vec![laterna_core::show_config::Group { name: "sh".into(), folder: root.join("sh"), restart: None }];
        let show = super::super::show::tests::show_in_memory(&root, groups).0;
        let view = Arc::new(Mutex::new(MeView { brightness: 1.0, keys: vec![Default::default(), Default::default()], ..Default::default() }));
        let (tx, rx) = channel();
        let s = Surface {
            mes: vec![Me { name: "LED".into(), view: view.clone() }],
            active: Arc::new(AtomicUsize::new(0)),
            show,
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
        let ids: Vec<String> = s.show.catalog.scenes().iter().map(|e| e.id.clone()).collect();
        s.midi(&[0x90, pad(ROW_PGM, 1), 127]);
        assert_eq!(rx.try_recv().unwrap(), (Some(0), Action::Program(1), Some(ids[1].clone())));
        assert_eq!(s.show.state.sel().as_deref(), Some(ids[1].as_str()), "switching selects");
        s.midi(&[0x90, pad(ROW_PVW, 0), 127]);
        assert_eq!(rx.try_recv().unwrap().1, Action::CueIndex(0));
        s.midi(&[0x90, pad(ROW_SEL, 1), 127]);
        assert_eq!(s.show.state.sel().as_deref(), Some(ids[1].as_str()), "SEL is the shared one");
        s.midi(&[0x90, pad(ROW_SEL, 1), 127]);
        assert_eq!(s.show.state.sel(), None, "again: none");
        s.show.state.set_sel(Some(ids[0].clone()));
        s.midi(&[0x90, pad(ROW_PGM, 5), 127]);
        assert!(rx.try_recv().is_err(), "an empty column does nothing");
        s.midi(&[0x90, pad(ROW_KEY, 0), 127]);
        assert!(rx.try_recv().is_err(), "a background has no button on the key rows");
        s.midi(&[0x90, CUT, 127]);
        assert_eq!(rx.try_recv().unwrap().1, Action::Cut);
        s.midi(&[0x90, SCENE, 127]);
        assert_eq!(rx.try_recv().unwrap(), (None, Action::SelectMe(0), None));
        s.midi(&[0x90, SCENE + 1, 127]);
        assert!(rx.try_recv().is_err(), "there is one ME");
        // the buttons over the faders: the beat for that value, with Shift the keys
        s.midi(&[0x90, TRACK, 127]);
        assert!(s.show.state.follows(&ids[0]).is_empty(), "the intensity itself follows nothing");
        s.midi(&[0x90, TRACK + 1, 127]);
        assert!(rx.try_recv().is_err());
        assert_eq!(s.show.state.follows(&ids[0])["level"]["mode"], "beat");
        s.midi(&[0x90, TRACK + 1, 127]);
        assert_eq!(s.show.state.follows(&ids[0])["level"]["band"], "bass");
        s.midi(&[0x90, TRACK + 1, 127]);
        assert!(s.show.state.follows(&ids[0]).is_empty());
        s.midi(&[0x90, SHIFT, 127]);
        s.midi(&[0x90, TRACK + 1, 127]);
        s.midi(&[0x80, SHIFT, 0]);
        assert_eq!(rx.try_recv().unwrap().1, Action::KeyAuto(1));
        // another layer: empty until the second patch is put there
        s.midi(&[0x90, pad(ROW_LAYER, 1), 127]);
        assert_eq!(s.show.state.layer("LED"), 1);
        s.midi(&[0x90, pad(ROW_PVW, 2), 127]);
        assert!(rx.try_recv().is_err());
        s.show.state.set_layout(&json!({"order": [], "restart": {}, "cap": {}, "vis": {}, "layers": {"LED": {"cols": 8, "slots": [[], [null, null, ids[1]]]}}})).unwrap();
        s.midi(&[0x90, pad(ROW_PVW, 2), 127]);
        assert_eq!(rx.try_recv().unwrap().1, Action::CueIndex(1));
        s.show.state.set_sel(Some(ids[0].clone()));
        // presets of the SEL patch (scene 0): Shift + pad stores, pad recalls
        s.midi(&[0x90, SHIFT, 127]);
        s.midi(&[0x90, pad(ROW_PRESETS, 2), 127]);
        s.midi(&[0x80, SHIFT, 0]);
        assert!(s.show.state.presets(&ids[0])[2]);
        // held: stores too; let go early: recalls
        s.midi(&[0x90, pad(ROW_PRESETS, 4), 127]);
        s.held();
        assert!(!s.show.state.presets(&ids[0])[4], "not yet");
        s.held.as_mut().unwrap().2 -= HOLD;
        s.held();
        s.midi(&[0x80, pad(ROW_PRESETS, 4), 0]);
        assert!(s.show.state.presets(&ids[0])[4]);
        s.show.controls.set_param(&ids[0], "level", json!(1.5));
        s.midi(&[0x90, pad(ROW_PRESETS, 4), 127]);
        assert_eq!(s.show.state.values(&ids[0])["level"], json!(1.5), "on letting go");
        s.midi(&[0x90, pad(ROW_PRESETS, 4), 0]);
        assert_ne!(s.show.state.values(&ids[0]).get("level"), Some(&json!(1.5)), "recalled");
        // the second row: 8 to 14; at the right the randomizer, below it reset
        s.midi(&[0x90, SHIFT, 127]);
        s.midi(&[0x90, pad(ROW_PRESETS + 1, 0), 127]);
        s.midi(&[0x90, pad(ROW_PRESETS + 1, 6), 127]);
        s.midi(&[0x80, SHIFT, 0]);
        assert_eq!(s.show.state.presets(&ids[0]), std::array::from_fn(|k| [2, 4, 7, 13].contains(&k)));
        s.midi(&[0x90, pad(ROW_PRESETS, 7), 127]);
        assert!(s.show.state.values(&ids[0]).contains_key("level"));
        s.midi(&[0x90, pad(ROW_PRESETS + 1, 7), 127]);
        assert!(s.show.state.values(&ids[0]).is_empty(), "the defaults");
        assert_eq!(s.show.state.presets(&ids[0]).iter().filter(|p| **p).count(), 4, "the presets stay");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A fader takes over once it reaches the value; then it sets it. Another SEL patch lets go of it.
    #[test]
    fn faders_pick_up() {
        let (mut s, rx, _view, root) = surface("faders");
        let id = s.show.catalog.scenes()[0].id.clone();
        s.show.state.set_sel(Some(id.clone()));
        let level = |s: &Surface| s.show.state.values(&id).get("level").and_then(|v| v.as_f64());
        // level is 0 (of 0..2): the fader at the top does nothing
        s.midi(&[0xB0, FADER + 1, 127]);
        assert_eq!(level(&s), None);
        s.midi(&[0xB0, FADER + 1, 64]);
        assert_eq!(level(&s), None, "not there yet");
        s.midi(&[0xB0, FADER + 1, 0]);
        assert_eq!(level(&s), Some(0.0), "crossed the value: caught");
        s.midi(&[0xB0, FADER + 1, 127]);
        assert_eq!(level(&s), Some(2.0), "the range");
        // the first one: how strongly the sound moves the patch, for every patch
        s.midi(&[0xB0, FADER, 0]);
        s.midi(&[0xB0, FADER, 127]);
        assert_eq!(s.show.state.values(&id)[super::super::source_thread::AUDIO], json!(2.0));
        // a colour: its hue; caught at green, up to blue
        s.midi(&[0xB0, FADER + 2, 0]);
        s.midi(&[0xB0, FADER + 2, 80]);
        let c = s.show.state.values(&id)["tint"].clone();
        assert!(c[2].as_f64().unwrap() > 0.95 && c[0].as_f64().unwrap() < 0.1, "{}", c);
        s.midi(&[0xB0, FADER + 2, 127]);
        assert_eq!(s.show.state.values(&id)["tint"], json!([1.0, 1.0, 1.0, 1.0]), "still caught, white at the top");
        // the master fader: the ME's brightness (1.0), caught at the top
        s.midi(&[0xB0, FADER + 8, 30]);
        assert!(rx.try_recv().is_err());
        s.midi(&[0xB0, FADER + 8, 127]);
        assert_eq!(rx.try_recv().unwrap().1, Action::Brightness(1.0));
        // another SEL patch: its faders let go, the master stays
        s.show.state.set_sel(Some(s.show.catalog.scenes()[1].id.clone()));
        s.midi(&[0xB0, FADER + 1, 100]);
        assert!(s.show.state.values(&s.show.catalog.scenes()[1].id).is_empty(), "let go");
        s.midi(&[0xB0, FADER + 8, 100]);
        assert!(rx.try_recv().is_ok(), "the brightness fader still holds");
        let _ = std::fs::remove_dir_all(&root);
    }
}
