//! What each pad, button and fader means for the show: `Input`s to `Command`s, the `Snapshot` to `Led`s. It follows
//! the active ME and switches it.
//!
//! The 8 × 8 pads, top to bottom (fixed: rows never move up when an ME has fewer keys), the columns the ME's
//! scenes (the first 8 of the bank):
//!   row 0   the bank (laterna_core::show::banks): which patches the columns are
//!   row 1   SEL (blue): the patch whose controls the faders move; a press on a pad of rows 2 to 5 selects it too
//!   row 2-3 KEY 1, KEY 2: arm / disarm the patch as that key (armed blinks); CUT or AUTO takes it
//!   row 4   PGM: straight on air
//!   row 5   PVW: cue
//!   row 6-7 the SEL patch's presets 1..7 and 8..14: a press recalls (on letting go), held 0.6 s or with Shift it stores; the last
//!           pads of these rows: the randomizer, and below it reset (the patch's defaults)
//! Round buttons, right from the top: ME 1, ME 2, two free, CUT beside the PGM row, AUTO beside PVW,
//! (free), tap tempo (away from AUTO). Bottom, over the faders: that fader's value is fixed (dark), follows the beat (red) or the sound (blinks; the bass, unless set
//! otherwise), one after the other; with Shift the first two
//! are KEY 1 AUTO and KEY 2 AUTO. No FTB here: a stray press must not black out the show.
//! Faders 1..8: the SEL patch's first eight sliders (numbers with a range, and colours: their hue); the ninth: the ME's brightness.
//! A fader takes over only once it reaches the current value (pickup); `ControllerView` carries both.
//! Everything lit at full brightness; a pad with nothing on shows grey, the states colour.

use std::time::{Duration, Instant};

use laterna_core::show::catalog::Scene;
use laterna_core::api::command::{BeatCommand, Command, ControllerView, KeyCommand, MeCommand, MeId, SceneId, ShowCommand, ValueCommand};
use laterna_core::show::banks::{banks, Slots};
use laterna_core::show::state::PRESETS;
use laterna_core::api::snapshot::{ParamKind, ParamValue, Snapshot};

use crate::device::{Button, ButtonLight, Colour, Input, Led, Light, FADERS};
use crate::pickup::{Pickup, Target};

/// pad rows from the top
const ROW_BANK: usize = 0;
const ROW_SEL: usize = 1;
const ROW_KEY: usize = 2;
const KEY_ROWS: usize = 2;
const ROW_PGM: usize = 4;
const ROW_PVW: usize = 5;
const ROW_PRESETS: usize = 6;
/// presets in each of the two rows; after them the randomizer, below it reset
const PRESET_COLS: usize = 7;

/// the first round buttons on the right: the MEs
const MES: u8 = 2;
/// beside their rows
const CUT: Button = Button::Scene(ROW_PGM as u8);
const AUTO: Button = Button::Scene(ROW_PVW as u8);
const TAP: Button = Button::Scene(7);

/// a preset pad held this long stores
const HOLD: Duration = Duration::from_millis(600);

/// The active ME as the controller shows it, from one snapshot.
struct ApcView<'a> {
    s: &'a Snapshot,
    me: usize,
    banks: Slots,
    /// the bank shown
    bank: usize,
}

impl<'a> ApcView<'a> {
    fn of(s: &'a Snapshot) -> Option<ApcView<'a>> {
        let me = s.active.min(s.mes.len().checked_sub(1)?);
        let m = &s.mes[me];
        let banks = banks(&s.state, &m.name, &s.scenes, m.view.keys.len());
        Some(ApcView { me, banks, bank: m.bank, s })
    }
    fn me_name(&self) -> &str {
        &self.s.mes[self.me].name
    }
    /// the scene in a column of the bank shown
    fn at(&self, col: usize) -> Option<&'a Scene> {
        self.banks[self.bank].get(col).copied().flatten().map(|i| &self.s.scenes[i])
    }
    fn keys(&self) -> usize {
        self.s.mes[self.me].view.keys.len()
    }
    /// a scene's button on a row ("pvw", "pgm", "key1"…) is shown on this ME (the show state's `visible`)
    fn visible(&self, row: &str, e: &Scene) -> bool {
        self.s.state.visible(self.me_name(), row, e)
    }
    fn sel(&self) -> Option<String> {
        self.s.sel().map(String::from)
    }
    fn act(&self, c: MeCommand) -> Command {
        Command::Me(MeId(self.me), c)
    }

    /// the fader targets of the SEL scene (up to 8) and the brightness
    fn targets(&self) -> Vec<Option<Target>> {
        let mut t: Vec<Option<Target>> = vec![None; FADERS];
        if let Some((id, info)) = self.sel().and_then(|id| Some((id.clone(), self.s.scene(&id)?.1))) {
            let values = self.s.state.values(&id);
            let ranged = info.params.iter().filter_map(|p| match p.kind {
                ParamKind::Float { min: Some(min), max: Some(max) } if max > min => {
                    let value = values.get(&p.name).and_then(|v| v.as_f64()).or(p.default.as_f64()).unwrap_or(min);
                    Some(Target::Param { id: id.clone(), name: p.name.clone(), label: p.label.clone(), min, max, value })
                }
                ParamKind::Color => info.hues.get(&p.name).copied().map(|pos| Target::Hue { id: id.clone(), name: p.name.clone(), label: p.label.clone(), pos }),
                _ => None,
            });
            for (k, x) in ranged.take(FADERS - 1).enumerate() {
                t[k] = Some(x);
            }
        }
        t[FADERS - 1] = Some(Target::Brightness(self.s.mes[self.me].view.brightness));
        t
    }
}

fn values(id: &str, c: ValueCommand) -> Command {
    Command::Values(id.into(), c)
}

/// What the controller remembers between inputs: Shift, a preset pad held, the faders' pickup.
#[derive(Default)]
pub struct Layout {
    shift: bool,
    /// the preset pad held now: its slot (0..), the SEL scene and since when
    held: Option<(usize, String, Instant)>,
    /// the preset just stored (its slot): its pad lights up green
    stored: Option<(usize, Instant)>,
    faders: Pickup,
}

impl Layout {
    /// What the show is asked to do for one input, `s` the show now.
    pub fn input(&mut self, i: Input, s: &Snapshot, now: Instant) -> Vec<Command> {
        match i {
            Input::Button { button: Button::Shift, down: false } => {
                self.shift = false;
                vec![]
            }
            Input::Pad { row, col, down: false } => self.release(row, col, s),
            Input::Button { down: false, .. } => vec![],
            Input::Fader { index, value } => self.fader(index, value, s, now),
            _ => {
                let Some(v) = ApcView::of(s) else { return vec![] };
                match i {
                    Input::Pad { row, col, .. } => self.pad(&v, row, col, now),
                    Input::Button { button, .. } => self.button(&v, button),
                    Input::Fader { .. } => vec![],
                }
            }
        }
    }

    /// Time passing: a preset pad held long enough stores.
    pub fn tick(&mut self, s: &Snapshot, now: Instant) -> Vec<Command> {
        let mut out = vec![];
        if let Some((slot, id, _)) = self.held.take_if(|h| now.saturating_duration_since(h.2) >= HOLD) {
            out.push(self.store(&id, slot, now));
        }
        if let Some(v) = ApcView::of(s) {
            self.faders.bind(v.me, v.sel());
        }
        out
    }

    /// Where the controller is (the active ME, its bank, the SEL scene, the faders); `None` without an ME.
    pub fn controller(&self, s: &Snapshot, device: &str) -> Option<ControllerView> {
        let v = ApcView::of(s)?;
        let faders = self.faders.view(&v.targets());
        Some(ControllerView { device: Some(device.to_string()), me: v.me_name().to_string(), bank: v.bank, sel: v.sel(), faders })
    }

    fn release(&mut self, row: usize, col: usize, s: &Snapshot) -> Vec<Command> {
        // let go before it stored: recall
        match self.held.take_if(|h| preset_pad(h.0) == (row, col)) {
            Some((slot, id, _)) if s.state.presets(&id)[slot] => vec![values(&id, ValueCommand::RecallPreset(slot + 1))],
            _ => vec![],
        }
    }

    fn button(&mut self, v: &ApcView, b: Button) -> Vec<Command> {
        match b {
            Button::Shift => {
                self.shift = true;
                vec![]
            }
            CUT => vec![v.act(MeCommand::Cut)],
            AUTO => vec![v.act(MeCommand::Auto)],
            TAP => vec![Command::Show(ShowCommand::Beat(BeatCommand::Tap))],
            Button::Scene(k) if k < MES && (k as usize) < v.s.mes.len() => vec![Command::Show(ShowCommand::ActiveMe(MeId(k as usize)))],
            Button::Scene(_) => vec![],
            Button::Track(k) => {
                let k = k as usize;
                if self.shift {
                    if k < v.keys() {
                        return vec![v.act(MeCommand::Key(k, KeyCommand::Auto))];
                    }
                } else if let Some(Target::Param { id, name, .. } | Target::Hue { id, name, .. }) = &v.targets()[k] {
                    return vec![values(id, ValueCommand::NextFollow { name: name.clone() })];
                }
                vec![]
            }
        }
    }

    fn store(&mut self, id: &str, slot: usize, now: Instant) -> Command {
        self.stored = Some((slot, now));
        values(id, ValueCommand::StorePreset(slot + 1))
    }

    fn pad(&mut self, v: &ApcView, row: usize, col: usize, now: Instant) -> Vec<Command> {
        if row >= ROW_PRESETS {
            let Some(id) = v.sel() else { return vec![] };
            let slot = (row - ROW_PRESETS) * PRESET_COLS + col;
            if col == PRESET_COLS {
                return vec![values(&id, if row == ROW_PRESETS { ValueCommand::Randomize } else { ValueCommand::Reset })];
            }
            if self.shift {
                return vec![self.store(&id, slot, now)];
            }
            self.held = Some((slot, id, now));
            return vec![];
        }
        if row == ROW_BANK {
            return vec![Command::Show(ShowCommand::Bank(MeId(v.me), col))];
        }
        let Some(e) = v.at(col) else { return vec![] };
        let id = SceneId(e.id.clone());
        // switching selects
        let select = Command::Show(ShowCommand::Select(Some(id.clone())));
        match row {
            // SEL: the shared one; again: none
            ROW_SEL => vec![Command::Show(ShowCommand::Select((v.sel().as_deref() != Some(id.as_str())).then_some(id)))],
            r if (ROW_KEY..ROW_KEY + KEY_ROWS).contains(&r) => {
                let k = r - ROW_KEY;
                if k < v.keys() && v.visible(&format!("key{}", k + 1), e) {
                    vec![select, v.act(MeCommand::Key(k, KeyCommand::Arm(id)))]
                } else {
                    vec![]
                }
            }
            ROW_PGM if v.visible("pgm", e) => vec![select, v.act(MeCommand::Program(id))],
            ROW_PVW if v.visible("pvw", e) => vec![select, v.act(MeCommand::Cue(id))],
            _ => vec![],
        }
    }

    fn fader(&mut self, k: usize, hw: f64, s: &Snapshot, now: Instant) -> Vec<Command> {
        let Some(v) = ApcView::of(s) else { return vec![] };
        self.faders.bind(v.me, v.sel());
        let targets = v.targets();
        if !self.faders.moved(k, hw, targets[k].as_ref(), now) {
            return vec![];
        }
        match &targets[k] {
            Some(Target::Param { id, name, min, max, .. }) => vec![values(id, ValueCommand::Set { name: name.clone(), value: ParamValue::Float(min + hw * (max - min)) })],
            Some(Target::Hue { id, name, .. }) => vec![values(id, ValueCommand::Hue { name: name.clone(), pos: hw })],
            Some(Target::Brightness(_)) => vec![v.act(MeCommand::Brightness(hw as f32))],
            None => vec![],
        }
    }

    /// Every LED, `s` the show at `now`; none without an ME.
    pub fn leds(&self, s: &Snapshot, now: Instant) -> Vec<Led> {
        let Some(s) = ApcView::of(s) else { return vec![] };
        let mut out = vec![];
        let v = &s.s.mes[s.me].view;
        let sel = s.sel();
        let presets = sel.as_ref().map(|id| s.s.state.presets(id)).unwrap_or([false; PRESETS]);
        for row in 0..8 {
            for col in 0..8 {
                let light = match (row, s.at(col)) {
                    (ROW_PRESETS.., _) if col == PRESET_COLS => match sel {
                        Some(_) => Light::On(if row == ROW_PRESETS { Colour::Purple } else { Colour::Orange }),
                        None => Light::Off,
                    },
                    (ROW_PRESETS.., _) => {
                        let slot = (row - ROW_PRESETS) * PRESET_COLS + col;
                        if self.stored.is_some_and(|(c, t)| c == slot && now.saturating_duration_since(t) < Duration::from_millis(700)) {
                            Light::On(Colour::Green)
                        } else if self.held.as_ref().is_some_and(|h| h.0 == slot) {
                            Light::On(Colour::Yellow)
                        } else if sel.is_some() && presets[slot] {
                            Light::On(Colour::Blue)
                        } else {
                            Light::Off
                        }
                    }
                    (ROW_BANK, _) if s.bank == col => Light::On(Colour::Yellow),
                    (ROW_BANK, _) if s.banks[col].iter().any(|c| c.is_some()) => Light::On(Colour::Grey),
                    (ROW_BANK, _) | (_, None) => Light::Off,
                    (ROW_SEL, Some(e)) => Light::On(if sel.as_deref() == Some(e.id.as_str()) { Colour::Blue } else { Colour::Grey }),
                    (r, Some(e)) if (ROW_KEY..ROW_KEY + KEY_ROWS).contains(&r) => {
                        let k = r - ROW_KEY;
                        match v.keys.get(k) {
                            Some(d) if s.visible(&format!("key{}", k + 1), e) => {
                                let mine = d.src.as_deref() == Some(e.id.as_str());
                                let air = mine && d.shows();
                                match (mine, air, d.tie) {
                                    (true, _, true) => Light::Blink(if air { Colour::Red } else { Colour::Yellow }),
                                    (true, true, false) => Light::On(Colour::Red),
                                    (true, false, false) => Light::On(Colour::Yellow),
                                    _ => Light::On(Colour::Grey),
                                }
                            }
                            _ => Light::Off,
                        }
                    }
                    (ROW_PGM, Some(e)) if s.visible("pgm", e) => Light::On(if v.pgm.as_ref().is_some_and(|p| p.0 == e.id) { Colour::Red } else { Colour::Grey }),
                    (ROW_PVW, Some(e)) if s.visible("pvw", e) => Light::On(if v.pvw.as_ref().is_some_and(|p| p.0 == e.id) { Colour::Green } else { Colour::Grey }),
                    _ => Light::Off,
                };
                out.push(Led::Pad { row, col, light });
            }
        }
        let btn = |on: bool, blink: bool| if blink { ButtonLight::Blink } else if on { ButtonLight::On } else { ButtonLight::Off };
        let key = |k: usize| v.keys.get(k).map(|d| btn(d.shows(), d.tie)).unwrap_or(ButtonLight::Off);
        out.extend([
            Led::Button(CUT, btn(v.pvw.is_some(), false)),
            Led::Button(AUTO, btn(v.pvw.is_some(), v.mix.is_some())),
            // lit on the beat
            Led::Button(TAP, btn(s.s.beat.beat_at(now).is_some_and(|b| b.rem_euclid(1.0) < 0.3), false)),
        ]);
        out.extend((0..MES).map(|k| Led::Button(Button::Scene(k), btn(k as usize == s.me, false))));
        out.extend((MES..8).map(Button::Scene).filter(|b| ![CUT, AUTO, TAP].contains(b)).map(|b| Led::Button(b, ButtonLight::Off)));
        let follows = sel.map(|id| s.s.state.follows(&id)).unwrap_or_default();
        for (k, t) in s.targets().iter().take(8).enumerate() {
            let light = match t {
                _ if self.shift => key(k),
                Some(Target::Param { name, .. } | Target::Hue { name, .. }) => btn(follows.contains_key(name), follows.get(name).is_some_and(|a| a.mode() == "audio")),
                _ => ButtonLight::Off,
            };
            out.push(Led::Button(Button::Track(k as u8), light));
        }
        out
    }
}

/// The pad of a preset slot (0..): (row, column).
fn preset_pad(slot: usize) -> (usize, usize) {
    (ROW_PRESETS + slot / PRESET_COLS, slot % PRESET_COLS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    use laterna_core::show::state::ShowState;
    use laterna_core::api::snapshot::{KeyLayerView, MeSnapshot, MeView, Param, SceneInfo};
    use serde_json::json;

    fn scene(id: &str) -> Scene {
        Scene { id: id.into(), name: id.rsplit('/').next().unwrap().into(), group: 0, file: Default::default() }
    }

    /// Two shaders (each with the sound's intensity, a "level" slider 0..2 and a colour), one ME with two key layers.
    fn show(state: ShowState) -> Snapshot {
        let params = vec![
            Param { name: "@audio".into(), label: "audio".into(), kind: ParamKind::Float { min: Some(0.0), max: Some(2.0) }, default: ParamValue::Float(1.0) },
            Param { name: "level".into(), label: "level".into(), kind: ParamKind::Float { min: Some(0.0), max: Some(2.0) }, default: ParamValue::Float(0.0) },
            Param { name: "tint".into(), label: "tint".into(), kind: ParamKind::Color, default: ParamValue::Color([0.0, 1.0, 0.0, 1.0]) },
        ];
        let info = SceneInfo { params, hues: [("tint".to_string(), 0.33)].into(), ..Default::default() };
        let view = MeView { brightness: 1.0, keys: vec![KeyLayerView::default(), KeyLayerView::default()], ..Default::default() };
        Snapshot {
            mes: vec![MeSnapshot { name: "LED".into(), view: Arc::new(view), ..Default::default() }],
            scenes: Arc::new(vec![scene("sh/a"), scene("sh/b")]),
            info: vec![info.clone(), info],
            state: Arc::new(state),
            ..Default::default()
        }
    }

    fn sel(id: Option<&str>) -> Snapshot {
        show(ShowState::default().with_sel(id.map(String::from)))
    }

    /// A layout and the show it reads; `press` etc. return what it asks the show to do.
    struct Apc {
        l: Layout,
        s: Snapshot,
        now: Instant,
    }

    impl Apc {
        fn new() -> Apc {
            Apc { l: Layout::default(), s: show(ShowState::default()), now: Instant::now() }
        }
        fn input(&mut self, i: Input) -> Vec<Command> {
            self.l.input(i, &self.s, self.now)
        }
        fn press(&mut self, row: usize, col: usize) -> Vec<Command> {
            self.input(Input::Pad { row, col, down: true })
        }
        fn release(&mut self, row: usize, col: usize) -> Vec<Command> {
            self.input(Input::Pad { row, col, down: false })
        }
        fn button(&mut self, button: Button, down: bool) -> Vec<Command> {
            self.input(Input::Button { button, down })
        }
        fn fader(&mut self, index: usize, value: u8) -> Vec<Command> {
            self.input(Input::Fader { index, value: value as f64 / 127.0 })
        }
    }

    #[test]
    fn pads_and_buttons_act() {
        let mut a = Apc::new();
        let me = |c| Command::Me(MeId(0), c);
        let select = |id: &str| Command::Show(ShowCommand::Select(Some(id.into())));
        assert_eq!(a.press(ROW_PGM, 1), [select("sh/b"), me(MeCommand::Program("sh/b".into()))], "switching selects");
        assert_eq!(a.press(ROW_PVW, 0)[1], me(MeCommand::Cue("sh/a".into())));
        assert_eq!(a.press(ROW_SEL, 1), [select("sh/b")], "SEL is the shared one");
        a.s = sel(Some("sh/b"));
        assert_eq!(a.press(ROW_SEL, 1), [Command::Show(ShowCommand::Select(None))], "again: none");
        assert!(a.press(ROW_PGM, 5).is_empty(), "an empty column does nothing");
        assert!(a.press(ROW_KEY, 0).is_empty(), "a background has no button on the key rows");
        assert_eq!(a.button(CUT, true), [me(MeCommand::Cut)]);
        assert_eq!(a.button(TAP, true), [Command::Show(ShowCommand::Beat(BeatCommand::Tap))]);
        assert_eq!(a.button(Button::Scene(0), true), [Command::Show(ShowCommand::ActiveMe(MeId(0)))]);
        assert!(a.button(Button::Scene(1), true).is_empty(), "there is one ME");
        // the buttons over the faders: what the value follows, with Shift the keys
        assert_eq!(a.button(Button::Track(1), true), [Command::Values("sh/b".into(), ValueCommand::NextFollow { name: "level".into() })]);
        a.button(Button::Shift, true);
        assert_eq!(a.button(Button::Track(1), true), [me(MeCommand::Key(1, KeyCommand::Auto))]);
        a.button(Button::Shift, false);
        // another bank: empty until a scene is put there
        assert_eq!(a.press(ROW_BANK, 1), [Command::Show(ShowCommand::Bank(MeId(0), 1))]);
        let mut snap = show(ShowState::default());
        snap.mes[0].bank = 1;
        a.s = snap.clone();
        assert!(a.press(ROW_PVW, 2).is_empty());
        let state = ShowState::default().with_layout(laterna_core::show::state::Layout::parse(&json!({"order": [], "banks": {"LED": {"cols": 8, "slots": [[], [null, null, "sh/b"]]}}})).unwrap());
        snap.state = Arc::new(state);
        a.s = snap;
        assert_eq!(a.press(ROW_PVW, 2)[1], me(MeCommand::Cue("sh/b".into())));
    }

    #[test]
    fn presets_of_the_sel_scene() {
        let mut a = Apc::new();
        let values = |c| Command::Values("sh/a".into(), c);
        assert!(a.press(ROW_PRESETS, 2).is_empty(), "no SEL scene: nothing");
        a.s = sel(Some("sh/a"));
        // Shift + pad stores
        a.button(Button::Shift, true);
        assert_eq!(a.press(ROW_PRESETS, 2), [values(ValueCommand::StorePreset(3))]);
        a.button(Button::Shift, false);
        // held: stores too
        assert!(a.press(ROW_PRESETS, 4).is_empty());
        assert!(a.l.tick(&a.s, a.now).is_empty(), "not yet");
        assert_eq!(a.l.tick(&a.s, a.now + HOLD), [values(ValueCommand::StorePreset(5))]);
        assert!(a.release(ROW_PRESETS, 4).is_empty(), "stored already");
        // let go early: recalls, if it holds something
        a.press(ROW_PRESETS + 1, 0);
        assert!(a.release(ROW_PRESETS + 1, 0).is_empty(), "an empty slot");
        let state = ShowState::default().with_sel(Some("sh/a".into())).with_preset("sh/a", 8, Default::default());
        a.s = show(state);
        assert!(a.press(ROW_PRESETS + 1, 0).is_empty(), "on letting go");
        assert_eq!(a.release(ROW_PRESETS + 1, 0), [values(ValueCommand::RecallPreset(8))]);
        // at the right the randomizer, below it reset
        assert_eq!(a.press(ROW_PRESETS, 7), [values(ValueCommand::Randomize)]);
        assert_eq!(a.press(ROW_PRESETS + 1, 7), [values(ValueCommand::Reset)]);
    }

    /// A fader takes over once it reaches the value; then it sets it. Another SEL scene lets go of it.
    #[test]
    fn faders_pick_up() {
        let mut a = Apc::new();
        a.s = sel(Some("sh/a"));
        let set = |name: &str, v: f64| Command::Values("sh/a".into(), ValueCommand::Set { name: name.into(), value: ParamValue::Float(v) });
        // level is 0 (of 0..2): the fader at the top does nothing
        a.fader(1, 127);
        assert!(a.fader(1, 64).is_empty(), "not there yet");
        assert_eq!(a.fader(1, 0), [set("level", 0.0)], "crossed the value: caught");
        assert_eq!(a.fader(1, 127), [set("level", 2.0)], "the range");
        // the first one: how strongly the sound moves the scene
        a.fader(0, 0);
        assert_eq!(a.fader(0, 127), [set("@audio", 2.0)]);
        // a colour: its hue, caught where it is
        a.fader(2, 0);
        assert_eq!(a.fader(2, 64), [Command::Values("sh/a".into(), ValueCommand::Hue { name: "tint".into(), pos: 64.0 / 127.0 })]);
        // the master fader: the ME's brightness (1.0), caught at the top
        assert!(a.fader(8, 30).is_empty());
        assert_eq!(a.fader(8, 127), [Command::Me(MeId(0), MeCommand::Brightness(1.0))]);
        // another SEL scene: its faders let go, the master stays
        a.s = sel(Some("sh/b"));
        assert!(a.fader(1, 100).is_empty(), "let go");
        assert_eq!(a.fader(8, 100).len(), 1, "the brightness fader still holds");
    }

    /// What the faders move, for any view to show.
    #[test]
    fn the_controller_view() {
        let a = Apc { s: sel(Some("sh/a")), ..Apc::new() };
        let view = a.l.controller(&a.s, "APC mini mk2 Control").unwrap();
        assert_eq!((view.me.as_str(), view.sel.as_deref()), ("LED", Some("sh/a")));
        assert_eq!((view.faders[1].label.as_str(), view.faders[8].label.as_str()), ("level", "brightness"));
        assert!(a.l.controller(&Snapshot::default(), "APC").is_none(), "no ME");
    }

    /// Tally: PGM red, PVW green, SEL blue; CUT lit once something is cued.
    #[test]
    fn leds_show_the_me() {
        let mut s = sel(Some("sh/b"));
        s.mes[0].view = Arc::new(MeView { pgm: Some(("sh/a".into(), Default::default())), ..(*s.mes[0].view).clone() });
        let leds = Layout::default().leds(&s, Instant::now());
        let pad = |row, col| leds.iter().find_map(|l| match l {
            Led::Pad { row: r, col: c, light } if (*r, *c) == (row, col) => Some(*light),
            _ => None,
        });
        assert_eq!(pad(ROW_PGM, 0), Some(Light::On(Colour::Red)));
        assert_eq!(pad(ROW_PGM, 1), Some(Light::On(Colour::Grey)));
        assert_eq!(pad(ROW_PVW, 0), Some(Light::On(Colour::Grey)));
        assert_eq!(pad(ROW_SEL, 1), Some(Light::On(Colour::Blue)));
        assert_eq!(pad(ROW_PGM, 2), Some(Light::Off), "an empty column");
        assert_eq!(pad(ROW_PRESETS, 7), Some(Light::On(Colour::Purple)));
        assert_eq!(leds.len(), 64 + 8 + 8);
        assert!(leds.contains(&Led::Button(CUT, ButtonLight::Off)));
        assert!(leds.contains(&Led::Button(Button::Scene(0), ButtonLight::On)), "ME 1 is active");
    }
}
