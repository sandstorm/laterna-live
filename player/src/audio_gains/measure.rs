//! The maths of the measurement, as tools/audio-strength.ts does it: pictures compared, the target, the gains.
//!
//! Everything but the sound is the same in every run of a scene (the clock, the random seed), so what differs from the
//! run at level 0 is what the sound does.
//! - reaction: the mean difference to the silent run, per pixel and colour channel, over all frames, in % of full scale. It
//!   counts what the eye notices as "the sound does something", a change of brightness as much as one of shape.
//! - unrest: how much more the picture changes from one frame to the next than in the silent run: flicker.
//!
//! The target is the median reaction (or unrest) at level 1 of the scenes that react. A scene's gain is the level at which
//! it meets the target, between the measured levels on a log scale: the analysers work in dB, so a reaction does not
//! grow in proportion to the level.

use laterna_core::api::command::SceneId;
use laterna_core::api::render_job::AudioReaction;

/// The "audio" fader's levels each scene is rendered at, besides 0.
pub const LEVELS: [f64; 7] = [0.125, 0.25, 0.5, 1.0, 2.0, 4.0, 8.0];
/// LEVELS[AT_ONE] is 1: what the tables show.
const AT_ONE: usize = 3;
/// Below this reaction (% of full scale) at every level a scene does not react: no gain for it.
const REACTS: f64 = 0.05;

/// The mean difference of two pictures (RGBA), per pixel and colour channel (alpha left out), in % of full scale.
pub fn difference(x: &[u8], y: &[u8]) -> f64 {
    let sum: u64 = x.chunks_exact(4).zip(y.chunks_exact(4)).map(|(a, b)| (0..3).map(|c| a[c].abs_diff(b[c]) as u64).sum::<u64>()).sum();
    let pixels = (x.len().min(y.len()) / 4).max(1);
    sum as f64 / (pixels as f64 * 3.0 * 255.0) * 100.0
}

fn mean(values: impl Iterator<Item = f64>) -> f64 {
    let (sum, n) = values.fold((0.0, 0), |(sum, n), v| (sum + v, n + 1));
    sum / n.max(1) as f64
}

/// How much a run changes from one frame to the next.
pub fn motion(frames: &[Vec<u8>]) -> f64 {
    mean(frames.windows(2).map(|pair| difference(&pair[1], &pair[0])))
}

/// A run at a level, compared with the silent one (`still`: its motion): its reaction and its unrest.
pub fn compare(silent: &[Vec<u8>], still: f64, heard: &[Vec<u8>]) -> (f64, f64) {
    let reaction = mean(heard.iter().zip(silent).map(|(h, s)| difference(h, s)));
    (reaction, (motion(heard) - still).max(0.0))
}

/// One scene at every level of LEVELS.
#[derive(Clone, Debug, PartialEq)]
pub struct Measured {
    pub scene: SceneId,
    pub reaction: [f64; LEVELS.len()],
    pub unrest: [f64; LEVELS.len()],
}

impl Measured {
    fn reacts(&self) -> bool {
        self.reaction.iter().any(|&r| r > REACTS)
    }
}

/// The level at which `values` meet `target`, between the measured levels on a log scale; beyond them the end.
pub fn level_for(values: &[f64; LEVELS.len()], target: f64) -> f64 {
    if target <= values[0] {
        return LEVELS[0];
    }
    for k in 1..LEVELS.len() {
        let (x0, y0, x1, y1) = (LEVELS[k - 1].log2(), values[k - 1], LEVELS[k].log2(), values[k]);
        if target <= y1 && y1 > y0 {
            return 2f64.powf(x0 + (target - y0) / (y1 - y0) * (x1 - x0));
        }
    }
    LEVELS[LEVELS.len() - 1]
}

/// The lower median (the tool's: of an even number, the lower middle one).
fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values.get(values.len().saturating_sub(1) / 2).copied().unwrap_or(0.0)
}

/// Each scene's reaction and unrest at level 1 and the gains that bring it to the median one, the weakest first.
pub fn reactions(measured: &[Measured]) -> Vec<AudioReaction> {
    let reacting: Vec<&Measured> = measured.iter().filter(|m| m.reacts()).collect();
    let target_reaction = median(reacting.iter().map(|m| m.reaction[AT_ONE]).collect());
    let target_unrest = median(reacting.iter().map(|m| m.unrest[AT_ONE]).collect());
    let gain = |m: &Measured, values: &[f64; LEVELS.len()], target: f64| m.reacts().then(|| (level_for(values, target) * 100.0).round() / 100.0);
    let mut rows: Vec<AudioReaction> = measured
        .iter()
        .map(|m| AudioReaction {
            scene: m.scene.clone(),
            reaction: m.reaction[AT_ONE],
            unrest: m.unrest[AT_ONE],
            by_reaction: gain(m, &m.reaction, target_reaction),
            by_unrest: gain(m, &m.unrest, target_unrest),
        })
        .collect();
    rows.sort_by(|a, b| a.reaction.total_cmp(&b.reaction));
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn differences_are_in_percent_of_full_scale() {
        let (black, white) = ([0, 0, 0, 255].repeat(4), [255, 255, 255, 0].repeat(4));
        assert_eq!(difference(&black, &white), 100.0, "alpha left out");
        let half: Vec<u8> = [[255u8, 255, 255, 255], [0, 0, 0, 255]].concat().repeat(2);
        assert_eq!(difference(&black, &half), 50.0);
        assert_eq!(motion(&[black.clone(), white.clone(), white.clone()]), 50.0, "one change in two steps");
        let (reaction, unrest) = compare(&[black.clone(), black.clone()], 0.0, &[black.clone(), white.clone()]);
        assert_eq!((reaction, unrest), (50.0, 100.0));
        assert_eq!(compare(&[black.clone(), white.clone()], 100.0, &[black, white]), (0.0, 0.0), "as restless as the silent run");
    }

    #[test]
    fn the_gain_is_found_between_levels_on_a_log_scale() {
        // reaction 1 at level 0.125, 1 more each doubling
        let values = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
        assert_eq!(level_for(&values, 4.0), 1.0);
        assert!((level_for(&values, 4.5) - 2f64.sqrt()).abs() < 1e-9, "half way between 1 and 2 on a log scale");
        assert_eq!((level_for(&values, 0.5), level_for(&values, 9.0)), (0.125, 8.0), "beyond them: the end");
        assert_eq!(level_for(&[1.0, 1.0, 1.0, 3.0, 3.0, 3.0, 3.0], 2.0), 2f64.powf(-0.5), "flat stretches skipped");
    }

    #[test]
    fn scenes_are_brought_to_the_median() {
        let scene = |id: &str, k: f64| Measured { scene: id.into(), reaction: [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0].map(|r| r * k), unrest: [0.1; 7].map(|u| u * k) };
        let silent = Measured { scene: "deaf".into(), reaction: [0.0; 7], unrest: [0.0; 7] };
        let rows = reactions(&[scene("strong", 2.0), scene("middle", 1.0), scene("weak", 0.5), silent]);
        let names: Vec<&str> = rows.iter().map(|r| r.scene.as_str()).collect();
        assert_eq!(names, ["deaf", "weak", "middle", "strong"], "the weakest first");
        let by_reaction: Vec<Option<f64>> = rows.iter().map(|r| r.by_reaction).collect();
        // strong at 2: 4 is reached where its reaction is 2*(log2(l)+4) = 4 → l = 0.25; weak: 0.5*(log2(l)+4) = 4 → l = 16, beyond: 8
        assert_eq!(by_reaction, [None, Some(8.0), Some(1.0), Some(0.25)]);
        assert_eq!(rows[2].by_unrest, Some(0.13), "flat unrest: the lowest level that meets it");
    }
}
