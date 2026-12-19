//! Fader pickup: a fader takes over a value only once it reaches it, so a fader left somewhere else never makes the
//! value jump.

use std::time::{Duration, Instant};

use laterna_core::api::command::FaderView;
use laterna_core::show::brightness::Brightness;

use crate::device::FADERS;

/// a fader closer than this to the value takes over
const CATCH: f64 = 0.02;

/// What a fader moves: a number or a colour's hue of the SEL scene, or the ME's brightness.
#[derive(Clone)]
pub enum Target {
    Param { id: String, name: String, label: String, min: f64, max: f64, value: f64 },
    Hue { id: String, name: String, label: String, pos: f64 },
    Brightness(Brightness),
}

impl Target {
    /// the current value, 0..1
    pub fn norm(&self) -> f64 {
        match self {
            Target::Param { min, max, value, .. } => ((value - min) / (max - min)).clamp(0.0, 1.0),
            Target::Hue { pos, .. } => *pos,
            Target::Brightness(b) => b.get() as f64,
        }
    }

    pub fn label(&self) -> String {
        match self {
            Target::Param { label, .. } | Target::Hue { label, .. } => label.clone(),
            Target::Brightness(_) => "brightness".into(),
        }
    }
}

#[derive(Default, Clone, Copy)]
struct Fader {
    /// where it is, 0..1 (once moved)
    hardware: Option<f64>,
    picked_up: bool,
    /// the value it last set (0..1) and when: a change from elsewhere lets go of it
    set: Option<(f64, Instant)>,
}

/// The nine faders: where each is and whether it has caught its value.
#[derive(Default)]
pub struct Pickup {
    faders: [Fader; FADERS],
    /// (ME, SEL scene) the faders were bound to: another lets go of them
    bound: Option<(usize, Option<String>)>,
}

impl Pickup {
    /// Another ME or SEL scene: the faders let go (they are somewhere else than the new values); the last one (the
    /// ME's brightness) only for another ME.
    pub fn bind(&mut self, me: usize, sel: Option<String>) {
        let now = Some((me, sel));
        if self.bound != now {
            let me_changed = self.bound.as_ref().map(|b| b.0) != Some(me);
            for (k, f) in self.faders.iter_mut().enumerate() {
                if k < FADERS - 1 || me_changed {
                    f.picked_up = false;
                    f.set = None;
                }
            }
            self.bound = now;
        }
    }

    /// Fader `k` moved to `hw` (0..1): whether it now sets `target`.
    pub fn moved(&mut self, k: usize, hw: f64, target: Option<&Target>, now: Instant) -> bool {
        let f = &mut self.faders[k];
        let Some(t) = target else {
            f.hardware = Some(hw);
            return false;
        };
        let value = t.norm();
        // set from elsewhere since (another control surface, a preset): pick it up again (what it set arrives a frame late)
        if f.picked_up && f.set.is_some_and(|(x, at)| (x - value).abs() > CATCH && now.saturating_duration_since(at) > Duration::from_millis(300)) {
            f.picked_up = false;
        }
        if !f.picked_up {
            let crossed = f.hardware.is_some_and(|p| (p - value).signum() != (hw - value).signum());
            f.picked_up = crossed || (hw - value).abs() <= CATCH;
        }
        f.hardware = Some(hw);
        if f.picked_up {
            f.set = Some((hw, now));
        }
        f.picked_up
    }

    /// Each fader with what it moves.
    pub fn view(&self, targets: &[Option<Target>]) -> Vec<FaderView> {
        targets
            .iter()
            .zip(&self.faders)
            .map(|(t, f)| match t {
                Some(t) => FaderView { label: t.label(), value: t.norm(), hardware: f.hardware, picked_up: f.picked_up },
                None => FaderView { label: String::new(), value: 0.0, hardware: f.hardware, picked_up: false },
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caught_on_crossing_or_near() {
        let mut p = Pickup::default();
        let t = Target::Brightness(Brightness::new(0.5));
        let now = Instant::now();
        assert!(!p.moved(8, 1.0, Some(&t), now), "far away");
        assert!(!p.moved(8, 0.8, Some(&t), now));
        assert!(p.moved(8, 0.2, Some(&t), now), "crossed");
        let mut p = Pickup::default();
        assert!(p.moved(8, 0.51, Some(&t), now), "close enough");
        assert!(!p.moved(0, 0.5, None, now), "nothing to move");
    }

    /// Set from elsewhere: the fader lets go, once what it set itself had time to arrive.
    #[test]
    fn a_change_from_elsewhere_lets_go() {
        let mut p = Pickup::default();
        let now = Instant::now();
        assert!(p.moved(8, 0.5, Some(&Target::Brightness(Brightness::new(0.5))), now));
        assert!(p.moved(8, 0.6, Some(&Target::Brightness(Brightness::new(0.1))), now + Duration::from_millis(100)), "its own value, a frame late");
        assert!(!p.moved(8, 0.7, Some(&Target::Brightness(Brightness::new(0.1))), now + Duration::from_millis(500)));
    }
}
