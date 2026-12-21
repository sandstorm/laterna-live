//! The `Snapshot` as the APC's lights: the pads, the round buttons on the right, and the animation buttons over the
//! faders. The pads' colours as in the Web UI: red is on air, green comes with the next take, blue is the SEL scene
//! and its presets; what is active otherwise is white. A bank's pad is red or green when a scene of it is on air or comes next, the
//! bank shown bright, the others dimmed.

use std::time::Instant;

use laterna_core::api::command::DskId;
use laterna_core::api::me_view::{DskView, MeView};
use laterna_core::api::snapshot::Snapshot;
use laterna_core::show::catalog::Scene;
use laterna_core::show::state::{Row, PRESETS};

use super::grid::{preset_slot, AUTO, CUT, DSK_AUTO, DSK_ROWS, MES, PRESET_COLS, ROW_BANK, ROW_DSK, ROW_PGM, ROW_PRESETS, ROW_PVW, ROW_SEL, TAP};
use super::state::ApcMemory;
use super::view::ApcView;
use crate::device::{Button, ButtonLight, Colour, Led, Light};
use crate::pickup::Target;

/// A round button's light: blinking wins over on.
fn button_light(on: bool, blink: bool) -> ButtonLight {
    if blink {
        ButtonLight::Blink
    } else if on {
        ButtonLight::On
    } else {
        ButtonLight::Off
    }
}

/// On (in `colour`) when `active`, else grey.
fn on_or_grey(active: bool, colour: Colour) -> Light {
    Light::On(if active { colour } else { Colour::Grey })
}

impl ApcMemory {
    /// Every LED, `show` the show at `now`; none without an ME.
    pub fn leds(&self, show: &Snapshot, now: Instant) -> Vec<Led> {
        let Some(view) = ApcView::of(show, self.half) else { return vec![] };
        let mut out = vec![];
        for row in 0..8 {
            for col in 0..8 {
                out.push(Led::Pad { row, col, light: self.pad_light(&view, row, col) });
            }
        }
        out.extend(self.right_buttons(&view, now));
        out.extend(self.fader_buttons(&view));
        out
    }

    fn pad_light(&self, view: &ApcView, row: usize, col: usize) -> Light {
        let me = &view.show.mes[view.me].view;
        let sel = view.selected();
        match (row, view.at(col)) {
            (ROW_PRESETS.., _) if col == PRESET_COLS => match sel {
                Some(_) => Light::On(if row == ROW_PRESETS { Colour::Purple } else { Colour::Orange }),
                None => Light::Off,
            },
            (ROW_PRESETS.., _) => self.preset_light(view, preset_slot(row, col)),
            (ROW_BANK, _) => bank_light(view, me, col),
            (_, None) => Light::Off,
            (ROW_SEL, Some(scene)) => on_or_grey(sel.as_deref() == Some(scene.id.as_str()), Colour::Blue),
            (row, Some(scene)) if (ROW_DSK..ROW_DSK + DSK_ROWS).contains(&row) => dsk_light(view, me, row - ROW_DSK, scene),
            (ROW_PGM, Some(scene)) if view.visible(Row::Pgm, scene) => {
                on_or_grey(me.program.as_ref().is_some_and(|program| program.scene.0 == scene.id), Colour::Red)
            }
            (ROW_PVW, Some(scene)) if view.visible(Row::Pvw, scene) => {
                on_or_grey(me.preview.as_ref().is_some_and(|preview| preview.scene.0 == scene.id), Colour::Green)
            }
            _ => Light::Off,
        }
    }

    /// Held: white (until it is stored); a stored preset: blue.
    fn preset_light(&self, view: &ApcView, slot: usize) -> Light {
        let presets = view.selected().map(|id| view.show.state.controls(&id).filled_slots()).unwrap_or([false; PRESETS]);
        if self.held.as_ref().is_some_and(|held| held.0 == slot) {
            Light::On(Colour::White)
        } else if view.selected().is_some() && presets[slot] {
            Light::On(Colour::Blue)
        } else {
            Light::Off
        }
    }

    /// CUT and AUTO (lit with something on PVW, AUTO blinking while it mixes), the DSKs' AUTO (lit on air,
    /// blinking when the DSK goes with the next take), TAP on the beat, the MEs.
    fn right_buttons(&self, view: &ApcView, now: Instant) -> Vec<Led> {
        let me = &view.show.mes[view.me].view;
        let on_beat = view.show.beat.beat_at(now).is_some_and(|beat| beat.rem_euclid(1.0) < 0.3);
        let mut out = vec![
            Led::Button(CUT, button_light(me.preview.is_some(), false)),
            Led::Button(AUTO, button_light(me.preview.is_some(), me.transition_position.is_some())),
            Led::Button(TAP, button_light(on_beat, false)),
        ];
        out.extend((0..MES).map(|k| Led::Button(Button::Scene(k), button_light(k as usize == view.me, false))));
        let on_air = |k: usize| me.dsks.get(k).map_or(ButtonLight::Off, |dsk| button_light(dsk.shows(), dsk.tie));
        out.extend(DSK_AUTO.iter().enumerate().map(|(k, &b)| Led::Button(b, on_air(k))));
        let free = (MES..8).map(Button::Scene).filter(|b| ![CUT, AUTO, TAP].contains(b) && !DSK_AUTO.contains(b));
        out.extend(free.map(|b| Led::Button(b, ButtonLight::Off)));
        out
    }

    /// Over each fader: its value follows the beat (on) or the sound (blinks).
    fn fader_buttons(&self, view: &ApcView) -> Vec<Led> {
        let animations = view.selected().map(|id| view.show.state.controls(&id).animations().clone()).unwrap_or_default();
        let mut out = vec![];
        for (k, target) in view.targets().iter().take(8).enumerate() {
            let light = match target {
                Some(Target::Param { name, .. } | Target::Hue { name, .. }) => {
                    let by_sound = animations.get(name).is_some_and(|animation| animation.mode() == "audio");
                    button_light(animations.contains_key(name), by_sound)
                }
                _ => ButtonLight::Off,
            };
            out.push(Led::Button(Button::Track(k as u8), light));
        }
        out
    }
}

/// A bank's pad: red when a scene of it is on program (or in a key on air), green on preview (or armed), white with scenes in it, off
/// when empty; the bank shown at full brightness, the others dimmed. As the page's bank buttons.
fn bank_light(view: &ApcView, me: &MeView, bank: usize) -> Light {
    let ids: Vec<&str> = view.banks[bank].iter().flatten().map(|&i| view.show.scenes[i].id.as_str()).collect();
    let has = |id: Option<&str>| id.is_some_and(|id| ids.contains(&id));
    let mixing_in = me.transition_position.is_some() && has(me.preview.as_ref().map(|p| p.scene.as_str()));
    let on_air = mixing_in || has(me.program.as_ref().map(|p| p.scene.as_str())) || me.dsks.iter().any(|k| k.shows() && has(k.source.as_ref().map(|s| s.as_str())));
    let next = has(me.preview.as_ref().map(|p| p.scene.as_str())) || me.dsks.iter().any(|k| k.tie && has(k.source.as_ref().map(|s| s.as_str())));
    let colour = if on_air {
        Colour::Red
    } else if next {
        Colour::Green
    } else if ids.is_empty() && view.bank != bank {
        return Light::Off;
    } else {
        Colour::White
    };
    if view.bank == bank { Light::On(colour) } else { Light::Dim(colour) }
}

/// A DSK row's pad: the DSK's source is red on air (blinking: it goes with the next take), green when it comes with
/// the next take; any other scene grey.
fn dsk_light(view: &ApcView, me: &MeView, k: usize, scene: &Scene) -> Light {
    let key: Option<&DskView> = me.dsks.get(k);
    match key {
        Some(key) if view.visible(Row::Dsk(DskId(k as u8)), scene) => {
            let mine = key.source.as_ref().map(|s| s.as_str()) == Some(scene.id.as_str());
            let on_air = mine && key.shows();
            match (mine, on_air, key.tie) {
                (true, true, true) => Light::Blink(Colour::Red),
                (true, true, false) => Light::On(Colour::Red),
                (true, false, true) => Light::On(Colour::Green),
                _ => Light::On(Colour::Grey),
            }
        }
        _ => Light::Off,
    }
}
