use super::*;
use crate::tempo::CLEAR;

/// The `n`-th random number (0..1) of `name`: the same in every copy of a patch.
fn chance(name: &str, n: i64) -> f64 {
    let mut h = name.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) ^ (n as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((h ^ (h >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

/// Noise 0..1, the same each run.
fn noise(i: usize) -> f32 {
    chance("noise", i as i64) as f32 * 2.0 - 1.0
}

/// Kicks with a click on the beat, a snare on every second, hats between them, a chord and noise underneath. (Without click
/// and snare the hats are the clearest sound, and the network rightly takes them for the beat.)
fn music(bpm: f64, secs: f64, rate: f64) -> Vec<f32> {
    (0..(secs * rate) as usize)
        .map(|i| {
            let t = i as f64 / rate;
            let beat = t * bpm / 60.0;
            let since = beat.fract() * 60.0 / bpm;
            let off = (beat + 0.5).fract() * 60.0 / bpm;
            let kick = (std::f64::consts::TAU * (50.0 * since + 4.0 * (1.0 - (-since * 30.0).exp()))).sin() * (-since * 12.0).exp();
            let click = noise(i) as f64 * (-since * 300.0).exp();
            let snare = if beat as i64 % 2 == 1 { noise(i) as f64 * (-since * 20.0).exp() } else { 0.0 };
            let hat = noise(i) as f64 * (-off * 60.0).exp();
            let chord = [220.0, 277.0, 330.0].iter().map(|f| (std::f64::consts::TAU * f * t).sin()).sum::<f64>();
            (0.5 * kick + 0.4 * click + 0.4 * snare + 0.12 * hat + 0.05 * chord) as f32 + 0.01 * noise(i + 7)
        })
        .collect()
}

#[test]
fn finds_the_tempo_and_the_beat() {
    let net = Net::new().unwrap();
    for (bpm, rate) in [(90.0, 48000.0), (120.0, 44100.0), (128.0, 48000.0), (140.0, 48000.0), (174.0, 48000.0)] {
        let secs = 10.3;
        let e = net.estimate(&music(bpm, secs, rate), rate, None).unwrap();
        let found = if (e.bpm * 2.0 - bpm).abs() < 2.0 { e.bpm * 2.0 } else { e.bpm };
        assert!((found - bpm).abs() < 0.5, "{} found as {:?}", bpm, e);
        assert!(e.confidence > 0.3, "{}: {:?}", bpm, e);
        // the last kick
        let off = ((secs - e.ago) * bpm / 60.0 + 0.5).rem_euclid(1.0) - 0.5;
        assert!((off * 60.0 / bpm).abs() < 0.03, "{}: {:.0} ms beside the beat", bpm, off * 60000.0 / bpm);
    }
}

/// A whole recording: its tempo to a hundredth, its beats where they are from the start to the end.
#[test]
fn a_whole_song() {
    let net = Net::new().unwrap();
    let song = net.whole_song(&music(128.0, 60.0, 44100.0), 44100.0).unwrap();
    assert!((song.bpm - 128.0).abs() < 0.05, "{song:?}");
    let off = (song.first * 128.0 / 60.0 + 0.5).rem_euclid(1.0) - 0.5;
    assert!((off * 60.0 / 128.0).abs() < 0.03, "{song:?}");
    assert_eq!(net.whole_song(&[], 44100.0), None);
    assert_eq!(net.whole_song(&vec![0.0; 44100 * 30], 44100.0), None);
}

/// What it makes of a recording, as it would live: LATERNA_AUDIO=<48 kHz mono f32 raw file> cargo test recording -- --ignored
/// --nocapture. (ffmpeg -i x.ogg -ac 1 -ar 48000 -f f32le x.raw)
#[test]
#[ignore]
fn recording() {
    let bytes = std::fs::read(std::env::var("LATERNA_AUDIO").expect("LATERNA_AUDIO")).unwrap();
    let x: Vec<f32> = bytes.chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect();
    let (net, mut tempo) = (Net::new().unwrap(), Tempo::default());
    for secs in 1..=x.len() / 48000 {
        let e = net.estimate(&x[(secs * 48000).saturating_sub((MEMORY * 48000.0) as usize)..secs * 48000], 48000.0, tempo.known());
        tempo.heard(e, secs as f64);
        if secs % 2 == 0 {
            let heard = e.map_or("-".into(), |e| format!("{:6.1} ({:.2}, {})", e.bpm, e.confidence, e.in_bar.map_or("?".into(), |b| b.to_string())));
            let g = tempo.grid().map_or("-".into(), |g| format!("{:6.1} beat {:.2}", g.bpm(), g.beat(secs as f64)));
            println!("{:5.1} s  heard {}  shown {}", secs as f64, heard, g);
        }
    }
}

#[test]
fn noise_and_silence_have_no_tempo() {
    let net = Net::new().unwrap();
    assert_eq!(net.estimate(&vec![0.0; 48000 * 9], 48000.0, None), None);
    let e = net.estimate(&(0..48000 * 9).map(|i| 0.2 * noise(i)).collect::<Vec<_>>(), 48000.0, None);
    assert!(e.is_none_or(|e| e.confidence <= CLEAR), "{:?}", e);
}

/// Two stray taps leave the sound's tempo alone; four set it.
#[test]
fn stray_taps() {
    let mut t = Tempo::default();
    t.heard(Some(Estimate { bpm: 128.0, ago: 0.0, confidence: 0.8, in_bar: None }), 10.0);
    t.tap(11.0);
    t.tap(12.2);
    assert!(t.auto() && (t.grid().unwrap().bpm() - 128.0).abs() < 0.1);
    t.tap(13.4);
    t.tap(14.6);
    assert!(!t.auto() && (t.grid().unwrap().bpm() - 50.0).abs() < 0.1);
}
#[test]
fn the_tempo_is_followed_and_corrected() {
    let mut t = Tempo::default();
    let heard = |t: &mut Tempo, bpm: f64, now: f64| {
        let b = now * bpm / 60.0;
        t.heard(Some(Estimate { bpm, ago: b.fract() * 60.0 / bpm, confidence: 1.0, in_bar: None }), now);
    };
    heard(&mut t, 120.0, 10.1);
    assert!((t.grid().unwrap().beat(10.5)).fract().abs() < 1e-6, "10.5 s is a beat");
    // one odd estimate does nothing, a new tempo is taken over
    heard(&mut t, 90.0, 10.6);
    assert_eq!(t.grid().unwrap().bpm(), 120.0);
    for k in 0..12 {
        heard(&mut t, 90.0, 11.1 + k as f64 * 0.5);
    }
    let g = t.grid().unwrap();
    assert!((g.bpm() - 90.0).abs() < 1e-6);
    let off = (g.beat(20.0) + 0.5).rem_euclid(1.0) - 0.5;
    assert!(off.abs() < 0.02, "20 s is a beat at 90: {}", off);
    // ×2 stays with what is heard
    t.scale(20.0, 2.0);
    heard(&mut t, 90.0, 20.5);
    assert!((t.grid().unwrap().bpm() - 180.0).abs() < 1e-6);
    t.resync(21.3);
    assert_eq!(t.grid().unwrap().beat(21.3) % 16.0, 0.0);
    // TAP turns the detection off
    for k in 0..5 {
        t.tap(30.0 + k as f64 * 0.6);
    }
    assert!((t.grid().unwrap().bpm() - 100.0).abs() < 1e-6 && !t.auto());
    assert!(t.grid().unwrap().beat(32.4).fract().abs() < 1e-9);
    heard(&mut t, 90.0, 33.0);
    assert!((t.grid().unwrap().bpm() - 100.0).abs() < 1e-6);
}
