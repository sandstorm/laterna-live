//! `chance`: random numbers that are the same wherever they are drawn (an animation in every copy of a scene, automix).

/// The `n`-th random number (0..1) of `name`: the same in every copy of a patch.
pub fn chance(name: &str, n: i64) -> f64 {
    let mut h = name.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) ^ (n as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((h ^ (h >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_for_a_name_and_a_number() {
        assert_eq!(chance("a", 3), chance("a", 3));
        assert_ne!(chance("a", 3), chance("a", 4));
        assert_ne!(chance("a", 3), chance("b", 3));
        assert!((0..1000).all(|n| (0.0..1.0).contains(&chance("a", n))));
    }
}
