//! `drop_cause`: where a second's dropped frames came from, as far as it is known: a scene on air that fills the
//! GPU or took too long, the mixer itself, the display, or none of these.

use std::time::Duration;

use laterna_algo_frametime::{Cost, Stage, TimeWindowStats};
use laterna_show_types::ids::SceneId;

use super::health::Health;
use super::me::Me;

/// Where a second's drops came from, as far as it is known. `pace`: the time a frame has; `missed_by`: the last source
/// on air that missed a frame; `on_air`: the sources on air; `work`: the ME's own busiest frame (without waiting);
/// `swap_worst`: the longest swap; `window`: there is an output window.
pub fn drop_cause(pace: Duration, missed_by: Option<(&str, Option<Cost>)>, on_air: &[(&str, Option<Cost>)], second: &TimeWindowStats, work: Duration, swap_worst: Duration, window: bool) -> String {
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    // a scene on air that alone fills the GPU
    let gpu_bound = missed_by.iter().chain(on_air).filter_map(|(scene, cost)| cost.and_then(|cost| cost.gpu.filter(|gpu| *gpu > cost.mean)).map(|gpu| (scene, gpu)));
    if let Some((scene, gpu)) = gpu_bound.into_iter().find(|(_, gpu)| *gpu > pace.mul_f64(0.8)) {
        return format!("{} needs {:.0} ms of GPU, a frame has {:.0}", scene, ms(gpu), ms(pace));
    }
    if let Some((scene, cost)) = missed_by {
        return match cost {
            Some(cost) if cost.max > pace && cost.waits() => format!("{} took up to {:.0} ms, a frame has {:.0}; it computes {:.1} ms, the rest is waiting for the graphics driver", scene, ms(cost.max), ms(pace), ms(cost.cpu)),
            Some(cost) if cost.max > pace => format!("{} took up to {:.0} ms, a frame has {:.0}", scene, ms(cost.max), ms(pace)),
            _ => format!("{} was not done in time", scene),
        };
    }
    if work > pace {
        let busiest = Stage::ALL.into_iter().filter(|stage| !stage.idle()).max_by_key(|stage| second.worst.get(*stage)).unwrap();
        return format!("the mixer took {:.0} ms ({}), a frame has {:.0}", ms(work), busiest.name(), ms(pace));
    }
    if swap_worst > Duration::from_millis(4) {
        return format!("not the scene or the mixer: handing a frame to the display took up to {:.0} ms", ms(swap_worst));
    }
    format!("not the scene or the mixer: the GPU, {} or the system", if window { "the display" } else { "an output" })
}

impl Me {
    /// Where the last second's drops came from (see `drop_cause`).
    /// `second`: the last second's frame times. The cause is worked out only when frames dropped.
    pub(super) fn drop_cause(&self, second: &TimeWindowStats) -> impl FnOnce(&Health) -> String {
        let window = self.outputs.windows().pacing().map(|window| &**window);
        let pace = self.pacing.pace(window);
        let keys_on_air = self.dsks.iter().filter(|key| key.state.level() > 0.0).filter_map(|key| key.src.as_ref());
        let on_air: Vec<(SceneId, Option<Cost>)> = self.program.pgm.iter().chain(keys_on_air).map(|source| (source.name.clone(), source.cost())).collect();
        // a card's present waits for the card: not work
        let work = second.worst.work() - if self.pacing.clocked() { second.worst.get(Stage::Outputs) } else { Duration::ZERO };
        let (swap_worst, has_window, second) = (self.pacing.swap_worst(), window.is_some(), *second);
        move |health: &Health| {
            let missed_by = health.missed_by.as_ref().map(|source| (source.name.clone(), source.cost()));
            let on_air: Vec<(&str, Option<Cost>)> = on_air.iter().map(|(scene, cost)| (scene.as_str(), *cost)).collect();
            drop_cause(pace, missed_by.as_ref().map(|(scene, cost)| (scene.as_str(), *cost)), &on_air, &second, work, swap_worst, has_window)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(v: u64) -> Duration {
        Duration::from_millis(v)
    }

    fn cost(mean: u64, max: u64, gpu: Option<u64>) -> Option<Cost> {
        Some(Cost { mean: ms(mean), max: ms(max), gpu: gpu.map(ms), ..Default::default() })
    }

    #[test]
    fn drops_have_a_cause() {
        let w = TimeWindowStats::default();
        assert!(drop_cause(ms(20), None, &[("bg", cost(5, 6, Some(18)))], &w, ms(0), ms(0), true).starts_with("bg needs 18 ms of GPU"));
        assert!(drop_cause(ms(20), Some(("lt", cost(5, 30, None))), &[], &w, ms(0), ms(0), true).starts_with("lt took up to 30 ms"));
        assert!(drop_cause(ms(20), Some(("lt", None)), &[], &w, ms(0), ms(0), true).contains("not done in time"));
        assert!(drop_cause(ms(20), None, &[], &w, ms(25), ms(0), true).starts_with("the mixer took 25 ms"));
        assert!(drop_cause(ms(20), None, &[], &w, ms(0), ms(9), true).contains("handing a frame to the display took up to 9 ms"));
        assert!(drop_cause(ms(20), None, &[], &w, ms(0), ms(0), false).ends_with("the GPU, an output or the system"));
    }
}
