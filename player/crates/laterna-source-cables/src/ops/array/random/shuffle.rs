use crate::engine::Engine;

/// CABLES.shuffleArray (Math.seededRandom, from the end)
pub(super) fn shuffle(e: &mut Engine, a: &mut [f64]) {
    for i in (1..a.len()).rev() {
        let j = (e.seeded_random() * (i + 1) as f64).floor() as usize;
        a.swap(i, j);
    }
}
