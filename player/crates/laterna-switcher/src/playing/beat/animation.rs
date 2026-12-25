//! What an animated value (laterna-core's `Animation`) is at a moment of the beat (`Now`).

use laterna_show_types::chance::chance;
use laterna_show_types::ids::ControlName;
use laterna_show_types::controls::{Animation, Curve, Each, Ends, PICKED_CURVES, Signal};
use laterna_show_types::colour::{ColorWheel, Harmony};
use laterna_show_types::palette::Palette;
use laterna_source::ParamValue;

use super::beat::Now;

/// What a value moved by `animation` is `now`. `name`: the value's own; two that are random do not go together.
/// `level`: how far it goes from its first end (1: as set, 0: not at all; more: sooner at the other end).
pub fn animation_value(animation: &Animation, name: &ControlName, now: &Now, level: f64) -> ParamValue {
    let along_ends = match animation.signal {
        Signal::Level(band) => Position::Along(now.levels[band] as f64),
        Signal::Hits { band, each } => on_hits(animation, name, now, band, each),
        Signal::Beat { curve: curve @ (Curve::Random | Curve::RandomColor), beats } => random_on_beat(animation, curve, beats, name, now),
        Signal::Beat { curve, beats } => Position::Along(on_beat(curve, beats, name, now)),
    };
    let k = match along_ends {
        Position::Along(k) => (k * level).min(1.0),
        Position::RandomColor { n, p } => return any_color(animation, name, n, p, level),
    };
    match animation.ends {
        Ends::Numbers(a, b) => ParamValue::Float(a + (b - a) * k),
        Ends::Colors(a, b) => ParamValue::Color(between(a, b, k)),
    }
}

/// Where a following value is: 0..1 of the way between its ends, or on the way (`p`: 0..1) to the `n`-th random
/// colour.
enum Position {
    Along(f64),
    RandomColor { n: i64, p: f64 },
}

/// A step at each of the band's hits: to the other end, to a random number or colour; at once, or gliding (`soft`).
fn on_hits(animation: &Animation, name: &ControlName, now: &Now, band: usize, each: Each) -> Position {
    let (n, ago) = now.hits[band];
    let p = (ago / if animation.soft { now.release.max(0.4) } else { now.attack }).min(1.0);
    match each {
        Each::Switch => {
            let end = |n: i64| n.rem_euclid(2) as f64;
            Position::Along(end(n - 1) + (end(n) - end(n - 1)) * p)
        }
        Each::Random => Position::Along(step(name, n, p)),
        Each::RandomColor => Position::RandomColor { n, p },
    }
}

/// A random number or colour every `beats` beats; quickly there (the attack), or on the way all the time (`soft`).
fn random_on_beat(animation: &Animation, curve: Curve, beats: f64, name: &ControlName, now: &Now) -> Position {
    // (no tempo yet: the first one)
    let b = now.beat.unwrap_or(0.0) / beats;
    let (n, secs) = (b.floor(), beats * 60.0 / now.bpm.max(1.0));
    let p = if animation.soft { b - n } else { ((b - n) * secs / now.attack).min(1.0) };
    match curve {
        Curve::Random if now.beat.is_none() => Position::Along(0.0),
        Curve::Random => Position::Along(step(name, n as i64, p)),
        _ => Position::RandomColor { n: n as i64, p },
    }
}

/// `curve` once every `beats` beats (no tempo yet: 0).
fn on_beat(curve: Curve, beats: f64, name: &ControlName, now: &Now) -> f64 {
    let Some(beat) = now.beat else { return 0.0 };
    let n = (beat / beats).floor();
    along(curve, beat / beats - n, n as i64, beats * 60.0 / now.bpm.max(1.0), name, now)
}

/// On the way (`p`: 0..1) from one random colour to the `n`-th; as opaque as the first end (a number: the first end).
fn any_color(animation: &Animation, name: &ControlName, n: i64, p: f64, level: f64) -> ParamValue {
    match animation.ends {
        Ends::Colors(own, _) => ParamValue::Color(between(own, between(random_color(name, n - 1, own[3]), random_color(name, n, own[3]), p), level.min(1.0))),
        Ends::Numbers(a, _) => ParamValue::Float(a),
    }
}

fn between(a: [f64; 4], b: [f64; 4], k: f64) -> [f64; 4] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

/// On the way (`p`: 0..1) from one random number to the `n`-th.
fn step(name: &ControlName, n: i64, p: f64) -> f64 {
    let (a, b) = (chance(name.as_str(), n - 1), chance(name.as_str(), n));
    a + (b - a) * p
}

/// The `n`-th random colour of `name`: strong, and clearly another hue than the one before.
fn random_color(name: &ControlName, n: i64, alpha: f64) -> [f64; 4] {
    let hue = (chance(name.as_str(), 0) + n as f64 * 0.381_966 + 0.16 * chance(name.as_str(), n)).rem_euclid(1.0);
    let pale = 0.25 * chance(name.as_str(), n ^ 0x5555);
    let part = |off: f64| {
        let h = ((hue + off).fract() * 6.0 - 3.0).abs() - 1.0;
        pale + (1.0 - pale) * h.clamp(0.0, 1.0)
    };
    [part(0.0), part(2.0 / 3.0), part(1.0 / 3.0), alpha]
}

/// `curve` at `p` (0..1) of its `n`-th time, which takes `secs`: 0..1.
fn along(curve: Curve, p: f64, n: i64, secs: f64, name: &ControlName, now: &Now) -> f64 {
    match curve {
        Curve::Sine => 0.5 - 0.5 * (std::f64::consts::TAU * p).cos(),
        Curve::Triangle => 1.0 - (2.0 * p - 1.0).abs(),
        Curve::Square => (p < 0.5) as u8 as f64,
        Curve::Up => p,
        Curve::Down => 1.0 - p,
        Curve::Hit => {
            let t = p * secs;
            if t < now.attack { t / now.attack } else { (-(t - now.attack) / now.release).exp() }
        }
        Curve::Random | Curve::RandomColor => step(name, n, (p * secs / now.attack).min(1.0)),
        Curve::RandomCurve => {
            let one = PICKED_CURVES[(chance(name.as_str(), n) * PICKED_CURVES.len() as f64) as usize];
            along(one, p, n, secs, name, now)
        }
    }
}

/// The colours of a scene (`wheel`: as they are set) that are not as they are set: all of them in the `palette` its ME keeps,
/// else those connected to its main one (`harmony`). `moving`: its own values that follow something, as they are now. `now`
/// None: no beat, nothing moves.
pub fn colors_now(wheel: &ColorWheel, harmony: Option<Harmony>, palette: Option<&Palette>, moving: &[(ControlName, ParamValue)], now: Option<&Now>) -> Vec<(ControlName, ParamValue)> {
    match (palette, harmony) {
        (Some(palette), _) => {
            let kept = now.map_or(vec![], |now| palette.moving(|animation, name, level| animation_value(animation, name, now, level)));
            palette.applied(wheel, &kept)
        }
        (None, Some(harmony)) => wheel.connected(harmony, moving),
        (None, None) => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    #[test]
    fn values_animation() {
        let now = |beat: f64| Now { beat: Some(beat), bpm: 120.0, levels: [0.5, 0.0, 0.0, 1.0], hits: [(0, 9.0); 4], attack: 0.1, release: 0.2 };
        let number = |a: &Animation, name: &str, now: &Now| animation_value(a, &name.into(), now, 1.0).as_f64().unwrap();
        let a = |v: Value| serde_json::from_value::<Animation>(v).unwrap();
        let beat = |curve: &str, beats: f64| a(json!({"mode": "beat", "curve": curve, "beats": beats, "from": 10, "to": 20}));
        assert_eq!(number(&a(json!({"mode": "audio", "band": "bass", "from": 2, "to": 0})), "x", &now(0.0)), 1.0, "also downwards");
        assert!((number(&beat("sine", 4.0), "x", &now(2.0)) - 20.0).abs() < 1e-9);
        assert_eq!(number(&beat("up", 4.0), "x", &now(5.0)), 12.5);
        assert_eq!((number(&beat("square", 1.0), "x", &now(3.2)), number(&beat("square", 1.0), "x", &now(3.7))), (20.0, 10.0));
        assert!((number(&beat("hit", 1.0), "x", &now(8.2)) - 20.0).abs() < 1e-6, "0.1 s after the beat: the attack is over");
        assert!(number(&beat("hit", 1.0), "x", &now(8.9)) < 13.0);
        assert_eq!(number(&beat("sine", 4.0), "x", &Now::default()), 10.0, "no tempo yet");
        // random: within the range, stays during its time, differs between times and names
        let r = beat("random", 1.0);
        let v: Vec<f64> = (0..50).map(|k| number(&r, "x", &now(k as f64 + 0.5))).collect();
        assert!(v.iter().all(|v| (10.0..=20.0).contains(v)) && v.windows(2).all(|w| w[0] != w[1]));
        assert_eq!(number(&r, "x", &now(3.5)), number(&r, "x", &now(3.9)));
        assert_ne!(number(&r, "x", &now(3.5)), number(&r, "y", &now(3.5)));
        // soft: on the way all the time
        let soft = a(json!({"mode": "beat", "curve": "random", "beats": 1, "from": 10, "to": 20, "soft": true}));
        let (x, y, z) = (number(&soft, "x", &now(3.0)), number(&soft, "x", &now(3.5)), number(&soft, "x", &now(4.0)));
        assert!((y - (x + z) / 2.0).abs() < 1e-9 && x != z);
        // colours: between two, or any; the next one is clearly another
        let c = a(json!({"mode": "beat", "curve": "up", "beats": 1, "from": [0, 0, 0, 1], "to": [1, 0.5, 0, 1]}));
        assert_eq!(animation_value(&c, &"x".into(), &now(0.5), 1.0), ParamValue::Color([0.5, 0.25, 0.0, 1.0]));
        assert_eq!(animation_value(&c, &"x".into(), &now(0.5), 0.0), ParamValue::Color([0.0, 0.0, 0.0, 1.0]), "no intensity: the first end");
        let any = a(json!({"mode": "beat", "curve": "randomColor", "beats": 1, "from": [0, 0, 0, 0.5], "to": [1, 1, 1, 1]}));
        let cs: Vec<[f64; 4]> = (0..60).map(|k| animation_value(&any, &"x".into(), &now(k as f64 + 0.5), 1.0).as_color().unwrap()).collect();
        assert!(cs.iter().all(|c| c[3] == 0.5 && c[..3].iter().all(|v| (0.0..=1.0).contains(v))));
        assert!(cs.windows(2).all(|w| (0..3).map(|i| (w[0][i] - w[1][i]).abs()).sum::<f64>() > 0.4), "{:?}", cs);
        // a step at each hit: the other end, at once or gliding
        let hit = |n: i64, ago: f64| Now { hits: [(n, ago); 4], attack: 0.1, release: 0.4, ..Default::default() };
        let sw = |soft: bool| a(json!({"mode": "audio", "band": "bass", "each": "switch", "soft": soft, "from": 10, "to": 20}));
        assert_eq!((number(&sw(false), "x", &hit(3, 0.2)), number(&sw(false), "x", &hit(4, 0.2))), (20.0, 10.0));
        assert_eq!(number(&sw(true), "x", &hit(3, 0.2)), 15.0);
        let m = beat("randomCurve", 1.0);
        let at: std::collections::BTreeSet<i64> = (0..60).map(|k| (number(&m, "x", &now(k as f64 + 0.3)) * 1000.0) as i64).collect();
        assert!(at.len() >= 4, "several curves: {:?}", at);
    }

}
