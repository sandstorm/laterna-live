//! The scrub as a page drives it: marks that come a little late and unevenly, blocks of the device one after another.

use super::*;

/// A block of the device (s).
const DT: f64 = 256.0 / 48000.0;

/// What was heard in a block that began at `t` (seconds of the sound's clock).
struct Heard {
    t: f64,
    stretches: Vec<Stretch>,
}

impl Heard {
    fn loudest(&self) -> f32 {
        self.stretches.iter().map(|stretch| stretch.level.0.max(stretch.level.1)).fold(0.0, f32::max)
    }

    /// The speed of the loudest head (1: as it plays).
    fn speed(&self) -> f64 {
        let loudest = self.stretches.iter().max_by(|a, b| a.level.1.total_cmp(&b.level.1)).unwrap();
        (loudest.to - loudest.from) / DT
    }
}

/// The page says `marks` (its moment, the playhead there); each comes `late(n)` seconds after its moment. The blocks are worked out
/// until `until`, as the player does: `FOLLOW` behind.
fn play(marks: &[(f64, f64)], late: impl Fn(usize) -> f64, until: f64) -> Vec<Heard> {
    play_chunked(marks, late, until, |_| 0.0)
}

/// As `play`; the `k`-th block is asked for `chunk(k)` seconds beside where it is (a device that takes its queue in chunks).
fn play_chunked(marks: &[(f64, f64)], late: impl Fn(usize) -> f64, until: f64, chunk: impl Fn(usize) -> f64) -> Vec<Heard> {
    let mut scrub = Scrub::default();
    let mut said: Vec<ScrubMark> = marks.iter().enumerate().map(|(n, (moment, at))| ScrubMark { at: *at, moment: *moment, arrived: moment + late(n) }).collect();
    said.sort_by(|a, b| a.arrived.total_cmp(&b.arrived));
    let (mut heard, mut next, mut now) = (vec![], 0, 0.0);
    while now < until {
        while next < said.len() && said[next].arrived <= now {
            scrub.mark(said[next]);
            next += 1;
        }
        let t = now - FOLLOW;
        heard.push(Heard { t, stretches: scrub.advance(t + chunk(heard.len()), DT) });
        now += DT;
    }
    heard
}

/// The playhead moved at `speed` from 10 s on, a mark every 20 ms for `seconds`.
fn moving(speed: f64, seconds: f64) -> Vec<(f64, f64)> {
    (0..=(seconds / 0.02) as usize).map(|k| (k as f64 * 0.02, 10.0 + speed * k as f64 * 0.02)).collect()
}

/// Late by 3 to 8 ms, unevenly.
fn jitter(n: usize) -> f64 {
    0.003 + 0.005 * ((n * 7919) % 11) as f64 / 10.0
}

#[test]
fn follows_the_playhead_at_its_pace() {
    for speed in [0.25, 1.0, 3.0, -1.0, -0.5] {
        let heard = play(&moving(speed, 1.0), jitter, 0.9);
        for block in heard.iter().filter(|block| block.t > 0.15) {
            assert!((block.loudest() - 1.0).abs() < 1e-6, "{speed}: as loud as it is at {}", block.t);
            assert!((block.speed() - speed).abs() < 0.1 * speed.abs().max(0.5), "{speed}: {} at {}", block.speed(), block.t);
            // (the marks are known by their moments: the page's clock is taken to be the sound's, the least late of them)
            let to = block.stretches.iter().find(|stretch| stretch.level.1 > 0.0).unwrap().to;
            let expected = 10.0 + speed * (block.t + DT - 0.003);
            assert!((to - expected).abs() < 0.01 * speed.abs().max(1.0), "{speed}: at {to}, not {expected}");
        }
    }
}

/// Marks every 50 ms (the Speed Editor's shuttle) still make an even speed: the head goes on until the next one comes.
#[test]
fn far_apart_marks_make_an_even_speed() {
    let marks: Vec<_> = (0..=20).map(|k| (k as f64 * 0.05, 10.0 + 2.0 * k as f64 * 0.05)).collect();
    let heard = play(&marks, jitter, 0.9);
    let speeds: Vec<f64> = heard.iter().filter(|block| block.t > 0.2).map(Heard::speed).collect();
    let (slowest, fastest) = speeds.iter().fold((f64::MAX, f64::MIN), |(lo, hi), speed| (lo.min(*speed), hi.max(*speed)));
    assert!(slowest > 1.6 && fastest < 2.4, "{slowest}..{fastest}");
}

/// The device takes 10 ms at a time: the blocks are asked for unevenly, the pitch stays.
#[test]
fn a_device_that_takes_chunks() {
    let heard = play_chunked(&moving(1.0, 1.0), jitter, 0.9, |k| if k % 4 < 2 { 0.005 } else { -0.005 });
    let speeds: Vec<f64> = heard.iter().filter(|block| block.t > 0.2).map(Heard::speed).collect();
    assert!(speeds.iter().all(|speed| (speed - 1.0).abs() < 0.05), "{speeds:?}");
}

#[test]
fn standing_it_fades_out() {
    let heard = play(&moving(1.0, 0.5), jitter, 1.2);
    let stood = 0.5 + 0.003;
    let loud = |from: f64, to: f64| heard.iter().filter(|block| block.t > from && block.t < to).map(Heard::loudest).fold(0.0, f32::max);
    assert!(loud(stood + 0.05, stood + 0.07) > 0.9, "it slows down first");
    assert_eq!(loud(stood + STANDSTILL + 0.03, 1.2), 0.0, "silent after {} ms", (STANDSTILL + 0.03) * 1000.0);
    let last = heard.iter().rfind(|block| !block.stretches.is_empty()).unwrap();
    assert!(last.t < stood + STANDSTILL + 0.05, "the head is gone");
    // (slower and slower: tape that stops)
    let speeds: Vec<f64> = heard.iter().filter(|block| block.t > stood && block.loudest() > 0.0).map(Heard::speed).collect();
    assert!(speeds.windows(2).all(|pair| pair[1] <= pair[0] + 0.05), "{speeds:?}");
}

/// A single step (a frame, an arrow key): a short snippet at the new place, played as it is, that comes and goes without a click.
#[test]
fn a_step_plays_a_snippet() {
    let heard = play(&[(0.0, 10.0), (0.5, 12.0)], |_| 0.004, 1.0);
    let sounding: Vec<&Heard> = heard.iter().filter(|block| block.loudest() > 0.0).collect();
    let first = sounding.iter().position(|block| block.t > 0.4).unwrap();
    let snippet = &sounding[first..];
    let seconds = snippet.len() as f64 * DT;
    assert!((seconds - SNIPPET).abs() <= 2.0 * DT, "{} ms", seconds * 1000.0);
    assert!((snippet[0].stretches[0].from - 12.0).abs() < 1e-9 && snippet.iter().all(|block| (block.speed() - 1.0).abs() < 1e-9));
    let (begins, ends) = (snippet[0].stretches[0].level.0, snippet.last().unwrap().stretches[0].level.1);
    assert_eq!((begins, ends), (0.0, 0.0), "fades in and out");
    assert!(snippet.iter().any(|block| block.loudest() == 1.0));
}

/// Arrow keys held: a jump every 40 ms; each a snippet where it went, the one before fading out.
#[test]
fn jumps_in_a_row() {
    let marks: Vec<_> = (0..10).map(|k| (k as f64 * 0.04, 10.0 + k as f64)).collect();
    let heard = play(&marks, jitter, 0.6);
    for block in &heard {
        for stretch in &block.stretches {
            assert!((stretch.to - stretch.from).abs() <= DT + 1e-9, "never a jump within a head: {stretch:?}");
        }
    }
    let starts: Vec<f64> = heard.iter().flat_map(|block| &block.stretches).filter(|stretch| stretch.level.0 == 0.0 && stretch.level.1 > 0.0).map(|stretch| stretch.from.floor()).collect();
    assert_eq!(starts, (10..20).map(f64::from).collect::<Vec<_>>());
}

/// A turn of the wheel begins with a step; the movement that follows is tape, not snippets.
#[test]
fn moving_on_after_a_step_is_tape() {
    let mut marks = vec![(0.0, 5.0)];
    marks.extend(moving(0.5, 0.4).into_iter().map(|(moment, at)| (moment + 1.0, at)));
    let heard = play(&marks, jitter, 1.5);
    let late = heard.iter().filter(|block| block.t > 1.15 && block.t < 1.35);
    assert!(late.clone().all(|block| block.stretches.len() == 1 && (block.speed() - 0.5).abs() < 0.05), "one head, at the playhead's pace");
}

/// The marks of another page, whose clock is far from the first's: heard all the same.
#[test]
fn another_page() {
    let mut scrub = Scrub::default();
    for k in 0..10 {
        scrub.mark(ScrubMark { at: 1.0 + k as f64 * 0.01, moment: 500.0 + k as f64 * 0.02, arrived: k as f64 * 0.02 });
    }
    for k in 0..30 {
        scrub.mark(ScrubMark { at: 20.0 + k as f64 * 0.02, moment: 3.0 + k as f64 * 0.02, arrived: 0.3 + k as f64 * 0.02 });
    }
    let stretches: Vec<Stretch> = (0..60).flat_map(|k| scrub.advance(0.3 + k as f64 * DT, DT)).collect();
    assert!(stretches.iter().filter(|stretch| stretch.level.1 > 0.5).all(|stretch| stretch.from >= 20.0), "only the second page's place");
    assert!(stretches.iter().any(|stretch| stretch.level.1 > 0.5));
}
