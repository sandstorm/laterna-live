//! Exact outputs of Anim, recorded once (tests/pinned.txt: one line per case, f64 bits in hex).
//! Every change to the evaluation must keep them bit for bit.

use laterna_algo_keyframes::{easing, Anim, Key, LOOP_MIRROR, LOOP_OFF, LOOP_OFFSET, LOOP_REPEAT};
use serde_json::json;

const ALL_EASINGS: [u32; 31] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 99];

fn pushed(keys: &[(f64, f64, u32)], looping: u32) -> Anim {
    let mut a = Anim::default();
    for &(t, v, e) in keys {
        a.push_key(t, v, e);
    }
    a.looping = looping;
    a
}

fn ramp(from: f64, to: f64, step: f64) -> Vec<f64> {
    let n = ((to - from) / step).round() as usize;
    (0..=n).map(|i| from + i as f64 * step).collect()
}

/// times up, then down, then jumping around (the key index cache sees all three)
fn times(from: f64, to: f64, step: f64) -> Vec<f64> {
    let up = ramp(from, to, step);
    let mut t = up.clone();
    t.extend(up.iter().rev());
    let mut x: u32 = 12345;
    for _ in 0..40 {
        x = x.wrapping_mul(1103515245).wrapping_add(12345);
        t.push(from + (x >> 8) as f64 / (1u32 << 24) as f64 * (to - from));
    }
    t
}

fn values(a: &mut Anim, ts: &[f64]) -> Vec<f64> {
    ts.iter().map(|&t| a.value_at(t)).collect()
}

fn cases() -> Vec<(String, Vec<f64>)> {
    let mut out = vec![];
    let ts = times(-0.5, 4.0, 0.05);

    for e in ALL_EASINGS {
        let mut a = pushed(&[(0.5, 1.0, e), (2.0, -3.0, e), (3.0, 7.0, e)], LOOP_OFF);
        out.push((format!("easing-{e}"), values(&mut a, &ts)));
        let mut a = Anim::from_json(&json!({"keys": [{"t": 0.5, "v": 1.0, "e": e}, {"t": 2.0, "v": -3.0, "e": e}, {"t": 3.0, "v": 7.0, "e": 0}]}));
        out.push((format!("easing-json-{e}"), values(&mut a, &ts)));
    }

    // cubic spline: control points from the file, without, and the defaults of keys pushed in code
    let mut a = Anim::from_json(&json!({"keys": [
        {"t": 0.0, "v": 0.0, "e": 4, "cp1": [-0.3, 0.2], "cp2": [0.4, 1.5]},
        {"t": 1.0, "v": 2.0, "e": 4, "cp1": [-0.2, -1.0], "cp2": [0.25, 0.5]},
        {"t": 2.5, "v": -1.0, "e": 4},
        {"t": 3.0, "v": 1.0, "e": 4, "cp1": [-0.1, 0.0]}]}));
    out.push(("spline-json".into(), values(&mut a, &ts)));
    let mut a = pushed(&[(0.0, 0.0, 4), (0.4, 1.0, 4), (1.0, 3.0, 4), (2.0, -2.0, 4), (3.5, 0.5, 4)], LOOP_OFF);
    out.push(("spline-pushed".into(), values(&mut a, &ts)));
    // as a glTF loads: a key at 0, then the samples (the first one also at 0 here: duplicate time)
    let mut a = pushed(&[(0.0, 1.0, 4), (0.0, 1.0, 4), (0.3, 2.0, 4), (1.1, -1.0, 4), (2.0, 4.0, 4)], LOOP_OFF);
    out.push(("spline-gltf-dup".into(), values(&mut a, &ts)));
    let mut a = pushed(&[(0.0, 1.0, 4), (0.8, 2.0, 4), (1.1, -1.0, 4), (2.0, 4.0, 4)], LOOP_REPEAT);
    out.push(("spline-repeat".into(), values(&mut a, &times(-1.0, 9.0, 0.07))));

    // loops
    let lts = times(-1.0, 15.0, 0.13);
    for (name, l) in [("off", LOOP_OFF), ("repeat", LOOP_REPEAT), ("mirror", LOOP_MIRROR), ("offset", LOOP_OFFSET), ("5", 5)] {
        let mut a = pushed(&[(1.0, 2.0, easing::LINEAR), (2.0, 5.0, easing::CUBIC_INOUT), (4.0, -1.0, easing::LINEAR)], l);
        out.push((format!("loop-{name}"), values(&mut a, &lts)));
        let mut a = pushed(&[(1.0, 2.0, easing::BOUNCE_OUT)], l);
        out.push((format!("loop-one-key-{name}"), values(&mut a, &lts)));
    }

    // unsorted and duplicate times
    let mut a = Anim::from_json(&json!({"loop": 1, "keys": [
        {"t": 2.0, "v": 5.0, "e": 0}, {"t": 0.5, "v": 1.0, "e": 7}, {"t": 2.0, "v": 9.0, "e": 0},
        {"t": 1.0, "v": -2.0, "e": 13}, {"t": 0.5, "v": 3.0, "e": 0}, {"t": 3.0, "v": 0.0, "e": 0}]}));
    out.push(("unsorted-dup-json".into(), values(&mut a, &ts)));
    let mut a = pushed(&[(0.0, 1.0, 0), (1.0, 2.0, 0), (1.0, 4.0, 5), (1.0, 8.0, 0), (2.0, 0.0, 0)], LOOP_OFF);
    out.push(("dup-pushed".into(), values(&mut a, &ts)));

    // keys edited in place after use, left unsorted (cables ops do this): the lookup starts at the key found last
    let mut a = pushed(&[(0.1, 0.0, 0), (0.6, 1.0, 0), (2.0, 0.0, 0)], LOOP_REPEAT);
    let mut v = values(&mut a, &ramp(0.0, 1.9, 0.1));
    a.keys[0].time = 3.0;
    a.keys[1].time = 3.5;
    a.keys[1].value = 4.0;
    v.extend(values(&mut a, &times(1.5, 9.0, 0.11)));
    a.keys[1].time = 2.5;
    v.extend(values(&mut a, &times(1.5, 9.0, 0.11)));
    out.push(("edited-unsorted".into(), v));

    // clip keys
    let mut a = pushed(&[(0.0, 1.0, easing::LINEAR), (1.0, 5.0, easing::CLIP), (3.0, 9.0, easing::LINEAR), (4.0, 2.0, easing::CLIP)], LOOP_MIRROR);
    a.keys[1].clip_id = Some("_clipx".into());
    let cts = times(-0.5, 12.0, 0.09);
    out.push(("clip-none".into(), values(&mut a, &cts)));
    out.push(("clip-played".into(), cts.iter().map(|&t| a.value_at_with(t, &mut |id, perc| (id == "_clipx").then(|| perc * perc * 10.0 - 1.0))).collect()));

    // a constant (setValue on an empty Anim), and no keys
    let mut a = Anim::default();
    a.set_value(0.0, 4.25);
    out.push(("constant".into(), values(&mut a, &ts)));
    out.push(("empty".into(), values(&mut Anim::default(), &ts)));

    // from_json details: loop as bool / string, keys as an object, long names
    let mut a = Anim::from_json(&json!({"loop": true, "keys": {"0": {"time": 0.0, "value": 1.0, "e": "8"}, "1": {"t": "1.5", "v": 3.0, "e": 0}}}));
    out.push(("json-object-keys".into(), values(&mut a, &ts)));
    let mut a = Anim::from_json(&json!({"loop": "2", "keys": [{"t": 0.0, "v": 1.0, "e": 17}, {"t": 1.0, "v": 3.0, "e": 18}, {"t": 1.7, "v": 0.0}]}));
    out.push(("json-loop-string".into(), values(&mut a, &ts)));

    // the other reads
    let mut a = Anim::from_json(&json!({"loop": 3, "keys": [{"t": 0.25, "v": 1.0}, {"t": 1.0, "v": 2.0}, {"t": 1.0, "v": 2.5}, {"t": 2.75, "v": -1.0}]}));
    out.push(("key-index".into(), ts.iter().map(|&t| a.key_index(t) as f64).collect()));
    out.push(("loop-index".into(), ts.iter().map(|&t| a.loop_index(t)).collect()));
    out.push(("has-ended".into(), ts.iter().map(|&t| a.has_ended(t) as u8 as f64).collect()));
    out.push(("lengths".into(), vec![a.length(), a.length_loop(), a.has_clips() as u8 as f64]));
    out.push(("keys".into(), a.keys.iter().flat_map(|k: &Key| [k.time, k.value, k.easing as f64]).collect()));
    out
}

fn line(name: &str, v: &[f64]) -> String {
    let bits: Vec<String> = v.iter().map(|x| format!("{:016x}", x.to_bits())).collect();
    format!("{name} {}", bits.join(" "))
}

#[test]
fn pinned_values() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/pinned.txt");
    let now: Vec<String> = cases().iter().map(|(n, v)| line(n, v)).collect();
    if std::env::var("PIN_WRITE").is_ok() {
        std::fs::write(path, now.join("\n") + "\n").unwrap();
    }
    let pinned = std::fs::read_to_string(path).unwrap();
    let pinned: Vec<&str> = pinned.lines().collect();
    assert_eq!(pinned.len(), now.len(), "number of cases");
    for (p, n) in pinned.iter().zip(&now) {
        assert!(p == n, "case {} differs", n.split(' ').next().unwrap());
    }
}
