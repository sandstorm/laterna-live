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
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use laterna_core::catalog::Scene;
use laterna_core::command::{BeatCommand, Command, ControllerView, FaderView, KeyCommand, MeCommand, MeId, SceneId, ShowCommand, ValueCommand};
use laterna_core::handle::Handle;
use laterna_core::layers::{layers, Slots};
use laterna_core::show_state::PRESETS;
use laterna_core::snapshot::{ParamKind, Snapshot};
use midir::{MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};
use serde_json::json;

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


/// The running controller: stops (and darkens the device) when dropped.
pub struct Running {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Looks for the device (now and every two seconds) and runs it.
pub fn start(show: Handle, say: impl Fn(String) + Send + 'static) -> Running {
    let stop = Arc::new(AtomicBool::new(false));
    let mut s = Surface::new(show);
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
    Running { stop, thread: Some(thread) }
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

/// What the faders move: a number or a colour's hue of the SEL scene, or the ME's brightness.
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

/// The active ME as the controller shows it, from one snapshot.
struct ApcView {
    s: Arc<Snapshot>,
    me: usize,
    layers: Slots,
    /// the layer shown
    layer: usize,
}

impl ApcView {
    fn of(s: Arc<Snapshot>) -> Option<ApcView> {
        let me = s.active.min(s.mes.len().checked_sub(1)?);
        let m = &s.mes[me];
        let layers = layers(&s.state, &m.name, &s.scenes, m.view.keys.len());
        Some(ApcView { me, layers, layer: m.layer, s })
    }
    fn me_name(&self) -> &str {
        &self.s.mes[self.me].name
    }
    /// the scene in a column of the layer shown
    fn at(&self, col: usize) -> Option<&Scene> {
        self.layers[self.layer].get(col).copied().flatten().map(|i| &self.s.scenes[i])
    }
    fn keys(&self) -> usize {
        self.s.mes[self.me].view.keys.len()
    }
    /// a scene's button on a row ("pvw", "pgm", "dsk1"…) is shown on this ME (as the page decides it)
    fn visible(&self, row: &str, e: &Scene) -> bool {
        self.s.state.visible(self.me_name(), row, e)
    }
    fn sel(&self) -> Option<String> {
        self.s.sel().map(String::from)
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
    show: Handle,
    shift: bool,
    /// the preset pad held now: its slot (0..), the SEL scene and since when
    held: Option<(usize, String, Instant)>,
    /// the preset just stored (its slot): its pad lights up green
    stored: Option<(usize, Instant)>,
    faders: [Fader; FADERS],
    /// (ME, SEL scene) the faders were bound to: another lets go of them
    bound: Option<(usize, Option<String>)>,
    /// LED state sent, by note: (channel, velocity)
    leds: HashMap<u8, (u8, u8)>,
    /// what the page and the multiview show of it, as last sent
    shown: ControllerView,
    device: Option<String>,
}

impl Surface {
    fn new(show: Handle) -> Surface {
        Surface { show, shift: false, held: None, stored: None, faders: Default::default(), bound: None, leds: HashMap::new(), shown: Default::default(), device: None }
    }

    fn connected(&mut self, name: &str) {
        self.leds.clear();
        self.faders = Default::default();
        self.device = Some(name.to_string());
    }

    fn disconnected(&mut self) {
        self.leds.clear();
        self.shift = false;
        self.held = None;
        self.device = None;
        self.publish(ControllerView::default());
    }

    fn view(&self) -> Option<ApcView> {
        ApcView::of(self.show.snapshot())
    }

    fn send(&self, c: Command) {
        self.show.send(c);
    }

    fn act(&self, v: &ApcView, c: MeCommand) {
        self.send(Command::Me(MeId(v.me), c));
    }

    fn values(&self, id: &str, c: ValueCommand) {
        self.send(Command::Values(id.into(), c));
    }

    /// the fader targets of the SEL scene (up to 8) and the brightness
    fn targets(&self, v: &ApcView) -> Vec<Option<Target>> {
        let mut t: Vec<Option<Target>> = vec![None; FADERS];
        if let Some((id, info)) = v.sel().and_then(|id| Some((id.clone(), v.s.scene(&id)?.1))) {
            let values = v.s.state.values(&id);
            let ranged = info.params.iter().filter_map(|p| match p.kind {
                ParamKind::Float { min: Some(min), max: Some(max) } if max > min => {
                    let value = values.get(&p.name).and_then(|v| v.as_f64()).or(p.default.as_f64()).unwrap_or(min);
                    Some(Target::Param { id: id.clone(), name: p.name.clone(), label: p.label.clone(), min, max, value })
                }
                ParamKind::Color => info.hues.get(&p.name).and_then(|h| h.as_f64()).map(|pos| Target::Hue { id: id.clone(), name: p.name.clone(), label: p.label.clone(), pos }),
                _ => None,
            });
            for (k, x) in ranged.take(FADERS - 1).enumerate() {
                t[k] = Some(x);
            }
        }
        t[FADERS - 1] = Some(Target::Brightness(v.s.mes[v.me].view.brightness));
        t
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
            if self.show.snapshot().state.presets(&id)[slot] {
                self.values(&id, ValueCommand::RecallPreset(slot + 1));
            }
        }
    }

    fn press(&mut self, note: u8) {
        let Some(v) = self.view() else { return };
        match note {
            SHIFT => self.shift = true,
            0..=63 => self.pad(&v, 7 - note as usize / 8, note as usize % 8),
            n if n == CUT => self.act(&v, MeCommand::Cut),
            n if n == AUTO => self.act(&v, MeCommand::Auto),
            n if n == TAP => self.send(Command::Show(ShowCommand::Beat(BeatCommand::Tap))),
            n if (SCENE..SCENE + MES).contains(&n) => {
                let k = (n - SCENE) as usize;
                if k < v.s.mes.len() {
                    self.send(Command::Show(ShowCommand::ActiveMe(MeId(k))));
                }
            }
            n if (TRACK..TRACK + 8).contains(&n) => {
                let k = (n - TRACK) as usize;
                if self.shift {
                    if k < v.keys() {
                        self.act(&v, MeCommand::Key(k, KeyCommand::Auto));
                    }
                } else if let Some(Target::Param { id, name, .. } | Target::Hue { id, name, .. }) = &self.targets(&v)[k] {
                    self.values(id, ValueCommand::NextFollow { name: name.clone() });
                }
            }
            _ => {}
        }
    }

    fn store(&mut self, id: &str, slot: usize) {
        self.values(id, ValueCommand::StorePreset(slot + 1));
        self.stored = Some((slot, Instant::now()));
    }

    /// A preset pad held long enough stores.
    fn held(&mut self) {
        if let Some((slot, id, _)) = self.held.take_if(|h| h.2.elapsed() >= HOLD) {
            self.store(&id, slot);
        }
    }

    fn pad(&mut self, v: &ApcView, row: usize, col: usize) {
        if row >= ROW_PRESETS {
            if let Some(id) = v.sel() {
                let slot = (row - ROW_PRESETS) * PRESET_COLS + col;
                if col == PRESET_COLS {
                    self.values(&id, if row == ROW_PRESETS { ValueCommand::Randomize } else { ValueCommand::Reset });
                } else if self.shift {
                    self.store(&id, slot);
                } else {
                    self.held = Some((slot, id, Instant::now()));
                }
            }
            return;
        }
        if row == ROW_LAYER {
            return self.send(Command::Show(ShowCommand::Layer(MeId(v.me), col)));
        }
        let Some(e) = v.at(col) else { return };
        let id = SceneId(e.id.clone());
        // switching selects, as on the page
        let select = || self.send(Command::Show(ShowCommand::Select(Some(id.clone()))));
        match row {
            // SEL: the shared one (the page's strip follows); again: none
            ROW_SEL => self.send(Command::Show(ShowCommand::Select((v.sel().as_deref() != Some(id.as_str())).then_some(id.clone())))),
            r if (ROW_KEY..ROW_KEY + KEY_ROWS).contains(&r) => {
                let k = r - ROW_KEY;
                if k < v.keys() && v.visible(&format!("dsk{}", k + 1), e) {
                    select();
                    self.act(v, MeCommand::Key(k, KeyCommand::Arm(id.clone())));
                }
            }
            ROW_PGM if v.visible("pgm", e) => {
                select();
                self.act(v, MeCommand::Program(id.clone()))
            }
            ROW_PVW if v.visible("pvw", e) => {
                select();
                self.act(v, MeCommand::Cue(id.clone()))
            }
            _ => {}
        }
    }

    fn fader(&mut self, k: usize, hw: f64) {
        let Some(v) = self.view() else { return };
        self.rebind(&v);
        let targets = self.targets(&v);
        let f = &mut self.faders[k];
        let Some(t) = &targets[k] else {
            f.hw = Some(hw);
            return;
        };
        let now = t.norm();
        // set from elsewhere since (the page, a preset): pick it up again (what it set arrives a frame late)
        if f.caught && f.set.is_some_and(|(x, t)| (x - now).abs() > CATCH && t.elapsed() > Duration::from_millis(300)) {
            f.caught = false;
        }
        if !f.caught {
            let crossed = f.hw.is_some_and(|p| (p - now).signum() != (hw - now).signum());
            f.caught = crossed || (hw - now).abs() <= CATCH;
        }
        f.hw = Some(hw);
        if !f.caught {
            return;
        }
        f.set = Some((hw, Instant::now()));
        match t {
            Target::Param { id, name, min, max, .. } => self.values(id, ValueCommand::Set { name: name.clone(), value: json!(min + hw * (max - min)) }),
            Target::Hue { id, name, .. } => self.values(id, ValueCommand::Hue { name: name.clone(), pos: hw }),
            Target::Brightness(_) => self.act(&v, MeCommand::Brightness(hw as f32)),
        }
    }

    /// Another ME or SEL scene: the faders let go (they are somewhere else than the new values).
    fn rebind(&mut self, v: &ApcView) {
        let now = Some((v.me, v.sel()));
        if self.bound != now {
            let me_changed = self.bound.as_ref().map(|b| b.0) != Some(v.me);
            for (k, f) in self.faders.iter_mut().enumerate() {
                if k < FADERS - 1 || me_changed {
                    f.caught = false;
                    f.set = None;
                }
            }
            self.bound = now;
        }
    }

    /// What the page and the multiview show of the controller, when it changed.
    fn publish(&mut self, c: ControllerView) {
        if c != self.shown {
            self.shown = c.clone();
            self.send(Command::Show(ShowCommand::Controller(c)));
        }
    }

    fn tick(&mut self, c: &mut Conn) {
        self.held();
        let Some(v) = self.view() else { return };
        self.rebind(&v);
        let faders = self
            .targets(&v)
            .iter()
            .zip(&self.faders)
            .map(|(t, f)| match t {
                Some(t) => FaderView { label: t.label(), value: t.norm(), hw: f.hw, caught: f.caught },
                None => FaderView { label: String::new(), value: 0.0, hw: f.hw, caught: false },
            })
            .collect();
        self.publish(ControllerView { device: self.device.clone(), me: v.me_name().to_string(), layer: v.layer, sel: v.sel(), faders });
        for (note, (ch, vel)) in self.leds_of(&v) {
            if self.leds.get(&note) != Some(&(ch, vel)) {
                c.send(&[0x90 | ch, note, vel]);
                self.leds.insert(note, (ch, vel));
            }
        }
    }

    /// Every LED: (note, (channel, velocity)).
    fn leds_of(&self, s: &ApcView) -> Vec<(u8, (u8, u8))> {
        let mut out = vec![];
        let v = &s.s.mes[s.me].view;
        let sel = s.sel();
        let presets = sel.as_ref().map(|id| s.s.state.presets(id)).unwrap_or([false; PRESETS]);
        for row in 0..8 {
            for col in 0..8 {
                let note = pad_note(row, col);
                let led = match (row, s.at(col)) {
                    (ROW_PRESETS.., _) if col == PRESET_COLS => match sel {
                        Some(_) => (FULL, if row == ROW_PRESETS { PURPLE } else { ORANGE }),
                        None => (0, 0),
                    },
                    (ROW_PRESETS.., _) => {
                        let slot = (row - ROW_PRESETS) * PRESET_COLS + col;
                        if self.stored.is_some_and(|(c, t)| c == slot && t.elapsed() < Duration::from_millis(700)) {
                            (FULL, GREEN)
                        } else if self.held.as_ref().is_some_and(|h| h.0 == slot) {
                            (FULL, YELLOW)
                        } else if sel.is_some() && presets[slot] {
                            (FULL, BLUE)
                        } else {
                            (0, 0)
                        }
                    }
                    (ROW_LAYER, _) if s.layer == col => (FULL, YELLOW),
                    (ROW_LAYER, _) if s.layers[col].iter().any(|c| c.is_some()) => (FULL, GREY),
                    (ROW_LAYER, _) | (_, None) => (0, 0),
                    (ROW_SEL, Some(e)) => (FULL, if sel.as_deref() == Some(e.id.as_str()) { BLUE } else { GREY }),
                    (r, Some(e)) if (ROW_KEY..ROW_KEY + KEY_ROWS).contains(&r) => {
                        let k = r - ROW_KEY;
                        match v.keys.get(k) {
                            Some(d) if s.visible(&format!("dsk{}", k + 1), e) => {
                                let mine = d.src.as_deref() == Some(e.id.as_str());
                                let air = mine && d.shows();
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
                    (ROW_PGM, Some(e)) if s.visible("pgm", e) => (FULL, if v.pgm.as_ref().is_some_and(|p| p.0 == e.id) { RED } else { GREY }),
                    (ROW_PVW, Some(e)) if s.visible("pvw", e) => (FULL, if v.pvw.as_ref().is_some_and(|p| p.0 == e.id) { GREEN } else { GREY }),
                    _ => (0, 0),
                };
                out.push((note, led));
            }
        }
        let btn = |on: bool, blink: bool| (0, if blink { 2 } else if on { 1 } else { 0 });
        let key = |k: usize| v.keys.get(k).map(|d| btn(d.shows(), d.tie)).unwrap_or((0, 0));
        out.extend([
            (CUT, btn(v.pvw.is_some(), false)),
            (AUTO, btn(v.pvw.is_some(), v.mix.is_some())),
            // lit on the beat
            (TAP, btn(s.s.beat.beat_at(Instant::now()).is_some_and(|b| b.rem_euclid(1.0) < 0.3), false)),
        ]);
        out.extend((0..MES).map(|k| (SCENE + k, btn(k as usize == s.me, false))));
        out.extend((SCENE + MES..SCENE + 8).filter(|n| ![CUT, AUTO, TAP].contains(n)).map(|n| (n, (0, 0))));
        let follows = sel.map(|id| s.s.state.follows(&id)).unwrap_or_default();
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
mod tests {
    use super::*;
    use laterna_core::handle::{pair, Owner};
    use laterna_core::show_state::ShowState;
    use laterna_core::snapshot::{KeyLayerView, MeSnapshot, MeView, Param, SceneInfo};

    use super::pad_note as pad;

    fn scene(id: &str) -> Scene {
        Scene { id: id.into(), name: id.rsplit('/').next().unwrap().into(), group: 0, file: Default::default() }
    }

    /// Two shaders (each with the sound's intensity, a "level" slider 0..2 and a colour), one ME with two key layers.
    fn show(state: ShowState) -> Snapshot {
        let params = vec![
            Param { name: "@audio".into(), label: "audio".into(), kind: ParamKind::Float { min: Some(0.0), max: Some(2.0) }, default: json!(1.0) },
            Param { name: "level".into(), label: "level".into(), kind: ParamKind::Float { min: Some(0.0), max: Some(2.0) }, default: json!(0.0) },
            Param { name: "tint".into(), label: "tint".into(), kind: ParamKind::Color, default: json!([0, 1, 0, 1]) },
        ];
        let info = SceneInfo { params, hues: json!({"tint": 0.33}).as_object().unwrap().clone(), ..Default::default() };
        let view = MeView { brightness: 1.0, keys: vec![KeyLayerView::default(), KeyLayerView::default()], ..Default::default() };
        Snapshot {
            mes: vec![MeSnapshot { name: "LED".into(), view, ..Default::default() }],
            scenes: Arc::new(vec![scene("sh/a"), scene("sh/b")]),
            info: vec![info.clone(), info],
            state: Arc::new(state),
            ..Default::default()
        }
    }

    fn surface() -> (Surface, Owner) {
        let (h, owner) = pair();
        owner.publish(show(ShowState::default()));
        (Surface::new(h), owner)
    }

    fn sel(owner: &Owner, id: Option<&str>) {
        owner.publish(show(ShowState { sel: id.map(String::from), ..Default::default() }));
    }

    fn sent(owner: &Owner) -> Vec<Command> {
        owner.commands().collect()
    }

    #[test]
    fn pads_and_buttons_act() {
        let (mut s, owner) = surface();
        let me = |c| Command::Me(MeId(0), c);
        let select = |id: &str| Command::Show(ShowCommand::Select(Some(id.into())));
        s.midi(&[0x90, pad(ROW_PGM, 1), 127]);
        assert_eq!(sent(&owner), [select("sh/b"), me(MeCommand::Program("sh/b".into()))], "switching selects");
        s.midi(&[0x90, pad(ROW_PVW, 0), 127]);
        assert_eq!(sent(&owner)[1], me(MeCommand::Cue("sh/a".into())));
        s.midi(&[0x90, pad(ROW_SEL, 1), 127]);
        assert_eq!(sent(&owner), [select("sh/b")], "SEL is the shared one");
        sel(&owner, Some("sh/b"));
        s.midi(&[0x90, pad(ROW_SEL, 1), 127]);
        assert_eq!(sent(&owner), [Command::Show(ShowCommand::Select(None))], "again: none");
        s.midi(&[0x90, pad(ROW_PGM, 5), 127]);
        assert!(sent(&owner).is_empty(), "an empty column does nothing");
        s.midi(&[0x90, pad(ROW_KEY, 0), 127]);
        assert!(sent(&owner).is_empty(), "a background has no button on the key rows");
        s.midi(&[0x90, CUT, 127]);
        assert_eq!(sent(&owner), [me(MeCommand::Cut)]);
        s.midi(&[0x90, TAP, 127]);
        assert_eq!(sent(&owner), [Command::Show(ShowCommand::Beat(BeatCommand::Tap))]);
        s.midi(&[0x90, SCENE, 127]);
        assert_eq!(sent(&owner), [Command::Show(ShowCommand::ActiveMe(MeId(0)))]);
        s.midi(&[0x90, SCENE + 1, 127]);
        assert!(sent(&owner).is_empty(), "there is one ME");
        // the buttons over the faders: what the value follows, with Shift the keys
        s.midi(&[0x90, TRACK + 1, 127]);
        assert_eq!(sent(&owner), [Command::Values("sh/b".into(), ValueCommand::NextFollow { name: "level".into() })]);
        s.midi(&[0x90, SHIFT, 127]);
        s.midi(&[0x90, TRACK + 1, 127]);
        s.midi(&[0x80, SHIFT, 0]);
        assert_eq!(sent(&owner), [me(MeCommand::Key(1, KeyCommand::Auto))]);
        // another layer: empty until a scene is put there
        s.midi(&[0x90, pad(ROW_LAYER, 1), 127]);
        assert_eq!(sent(&owner), [Command::Show(ShowCommand::Layer(MeId(0), 1))]);
        let mut snap = show(ShowState::default());
        snap.mes[0].layer = 1;
        owner.publish(snap.clone());
        s.midi(&[0x90, pad(ROW_PVW, 2), 127]);
        assert!(sent(&owner).is_empty());
        let mut state = ShowState::default();
        state.set_layout(laterna_core::show_state::Layout::parse(&json!({"order": [], "layers": {"LED": {"cols": 8, "slots": [[], [null, null, "sh/b"]]}}})).unwrap());
        snap.state = Arc::new(state);
        owner.publish(snap);
        s.midi(&[0x90, pad(ROW_PVW, 2), 127]);
        assert_eq!(sent(&owner)[1], me(MeCommand::Cue("sh/b".into())));
    }

    #[test]
    fn presets_of_the_sel_scene() {
        let (mut s, owner) = surface();
        let values = |c| Command::Values("sh/a".into(), c);
        s.midi(&[0x90, pad(ROW_PRESETS, 2), 127]);
        assert!(sent(&owner).is_empty(), "no SEL scene: nothing");
        sel(&owner, Some("sh/a"));
        // Shift + pad stores
        s.midi(&[0x90, SHIFT, 127]);
        s.midi(&[0x90, pad(ROW_PRESETS, 2), 127]);
        s.midi(&[0x80, SHIFT, 0]);
        assert_eq!(sent(&owner), [values(ValueCommand::StorePreset(3))]);
        // held: stores too
        s.midi(&[0x90, pad(ROW_PRESETS, 4), 127]);
        s.held();
        assert!(sent(&owner).is_empty(), "not yet");
        s.held.as_mut().unwrap().2 -= HOLD;
        s.held();
        s.midi(&[0x80, pad(ROW_PRESETS, 4), 0]);
        assert_eq!(sent(&owner), [values(ValueCommand::StorePreset(5))]);
        // let go early: recalls, if it holds something
        s.midi(&[0x90, pad(ROW_PRESETS + 1, 0), 127]);
        s.midi(&[0x80, pad(ROW_PRESETS + 1, 0), 0]);
        assert!(sent(&owner).is_empty(), "an empty slot");
        let mut state = ShowState { sel: Some("sh/a".into()), ..Default::default() };
        state.store_preset("sh/a", 8, Default::default());
        owner.publish(show(state));
        s.midi(&[0x90, pad(ROW_PRESETS + 1, 0), 127]);
        assert!(sent(&owner).is_empty(), "on letting go");
        s.midi(&[0x90, pad(ROW_PRESETS + 1, 0), 0]);
        assert_eq!(sent(&owner), [values(ValueCommand::RecallPreset(8))]);
        // at the right the randomizer, below it reset
        s.midi(&[0x90, pad(ROW_PRESETS, 7), 127]);
        s.midi(&[0x90, pad(ROW_PRESETS + 1, 7), 127]);
        assert_eq!(sent(&owner), [values(ValueCommand::Randomize), values(ValueCommand::Reset)]);
    }

    /// A fader takes over once it reaches the value; then it sets it. Another SEL scene lets go of it.
    #[test]
    fn faders_pick_up() {
        let (mut s, owner) = surface();
        sel(&owner, Some("sh/a"));
        let set = |name: &str, v: f64| Command::Values("sh/a".into(), ValueCommand::Set { name: name.into(), value: json!(v) });
        // level is 0 (of 0..2): the fader at the top does nothing
        s.midi(&[0xB0, FADER + 1, 127]);
        s.midi(&[0xB0, FADER + 1, 64]);
        assert!(sent(&owner).is_empty(), "not there yet");
        s.midi(&[0xB0, FADER + 1, 0]);
        assert_eq!(sent(&owner), [set("level", 0.0)], "crossed the value: caught");
        s.midi(&[0xB0, FADER + 1, 127]);
        assert_eq!(sent(&owner), [set("level", 2.0)], "the range");
        // the first one: how strongly the sound moves the scene
        s.midi(&[0xB0, FADER, 0]);
        s.midi(&[0xB0, FADER, 127]);
        assert_eq!(sent(&owner), [set("@audio", 2.0)]);
        // a colour: its hue, caught where it is
        s.midi(&[0xB0, FADER + 2, 0]);
        s.midi(&[0xB0, FADER + 2, 64]);
        assert_eq!(sent(&owner), [Command::Values("sh/a".into(), ValueCommand::Hue { name: "tint".into(), pos: 64.0 / 127.0 })]);
        // the master fader: the ME's brightness (1.0), caught at the top
        s.midi(&[0xB0, FADER + 8, 30]);
        assert!(sent(&owner).is_empty());
        s.midi(&[0xB0, FADER + 8, 127]);
        assert_eq!(sent(&owner), [Command::Me(MeId(0), MeCommand::Brightness(1.0))]);
        // another SEL scene: its faders let go, the master stays
        sel(&owner, Some("sh/b"));
        s.midi(&[0xB0, FADER + 1, 100]);
        assert!(sent(&owner).is_empty(), "let go");
        s.midi(&[0xB0, FADER + 8, 100]);
        assert_eq!(sent(&owner).len(), 1, "the brightness fader still holds");
    }

    /// What the page shows of it goes out once, when it changes.
    #[test]
    fn the_page_sees_the_faders() {
        let (mut s, owner) = surface();
        sel(&owner, Some("sh/a"));
        s.connected("APC mini mk2 Control");
        let v = s.view().unwrap();
        let faders: Vec<FaderView> = s.targets(&v).iter().map(|t| FaderView { label: t.as_ref().map_or(String::new(), |t| t.label()), value: t.as_ref().map_or(0.0, |t| t.norm()), hw: None, caught: false }).collect();
        s.publish(ControllerView { device: s.device.clone(), me: "LED".into(), layer: 0, sel: Some("sh/a".into()), faders: faders.clone() });
        s.publish(ControllerView { device: s.device.clone(), me: "LED".into(), layer: 0, sel: Some("sh/a".into()), faders });
        let c = sent(&owner);
        assert_eq!(c.len(), 1);
        let Command::Show(ShowCommand::Controller(view)) = &c[0] else { panic!() };
        assert_eq!((view.faders[1].label.as_str(), view.faders[8].label.as_str()), ("level", "brightness"));
        s.disconnected();
        assert_eq!(sent(&owner), [Command::Show(ShowCommand::Controller(ControllerView::default()))]);
    }
}
