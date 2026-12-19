//! The protocol clock (frame k at k/60 s) and the frames a render writes.

use laterna_algo_frametime::{FrameTime, FrameRate};

/// The protocol's frame rate: frame k runs k/60 s after the start.
const RATE: FrameRate = FrameRate::per_second(60);

/// Seconds from the start to frame `k` (cables patches add `CLOCK_BASE`).
pub fn seconds(k: u64) -> f64 {
    FrameTime::new(k as i64, RATE).seconds()
}

/// "1,30,60" or "1-180" (inclusive) or a mix of both.
pub fn frame_list(spec: &str) -> Result<Vec<u64>, String> {
    let mut v = vec![];
    for part in spec.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()) {
        let bad = || format!("bad frame spec: {}", part);
        if let Some((a, b)) = part.split_once('-') {
            let (a, b): (u64, u64) = (a.parse().map_err(|_| bad())?, b.parse().map_err(|_| bad())?);
            v.extend(a..=b);
        } else {
            v.push(part.parse().map_err(|_| bad())?);
        }
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source_kinds::CLOCK_BASE;

    /// The protocol clock as it was computed before frame numbers: the same f64, bit for bit, so renders do not change.
    #[test]
    fn frame_times_are_bit_identical() {
        for k in 0..10_000u64 {
            assert_eq!(seconds(k).to_bits(), (k as f64 / 60.0).to_bits(), "shader frame {}", k);
            assert_eq!((CLOCK_BASE + seconds(k)).to_bits(), (CLOCK_BASE + k as f64 / 60.0).to_bits(), "patch frame {}", k);
        }
    }

    #[test]
    fn frame_lists() {
        assert_eq!(frame_list("1,30, 60").unwrap(), vec![1, 30, 60]);
        assert_eq!(frame_list("1-3,10").unwrap(), vec![1, 2, 3, 10]);
        assert!(frame_list("1-x").is_err());
    }
}
