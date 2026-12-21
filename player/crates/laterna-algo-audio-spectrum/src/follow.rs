//! `Follower`: a spectrum that rises at once and falls slowly, as a meter does: what the analyser gives jumps from frame to frame,
//! and a picture drawn from it flickers.

/// How fast the values follow the sound: seconds to come most of the way up (`attack`) and down (`release`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Follow {
    pub attack: f64,
    pub release: f64,
}

/// Follows a spectrum (bytes, as the analyser gives them) over time.
#[derive(Default)]
pub struct Follower {
    values: Vec<f64>,
    /// seconds of the last call
    at: Option<f64>,
}

impl Follower {
    /// `bytes` as they are followed at `at` seconds. The first call, another length or a clock that went back starts again from them.
    pub fn follow(&mut self, bytes: &mut [u8], at: f64, follow: Follow) {
        let since = self.at.map(|last| at - last).filter(|since| *since >= 0.0 && self.values.len() == bytes.len());
        self.at = Some(at);
        let Some(since) = since else {
            self.values = bytes.iter().map(|byte| *byte as f64).collect();
            return;
        };
        let share = |seconds: f64| 1.0 - (-since / seconds.max(1e-4)).exp();
        let (up, down) = (share(follow.attack), share(follow.release));
        for (value, byte) in self.values.iter_mut().zip(bytes.iter_mut()) {
            let heard = *byte as f64;
            *value += (heard - *value) * if heard > *value { up } else { down };
            *byte = value.round() as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn up_at_once_down_slowly() {
        let follow = Follow { attack: 0.001, release: 0.25 };
        let mut follower = Follower::default();
        let mut loud = [200u8, 0];
        follower.follow(&mut loud, 0.0, follow);
        assert_eq!(loud, [200, 0], "as it is at first");
        let mut quiet = [0u8, 255];
        follower.follow(&mut quiet, 0.02, follow);
        assert_eq!(quiet[1], 255, "up at once");
        assert!((180..195).contains(&quiet[0]), "down by a little: {}", quiet[0]);
        let mut later = [0u8, 255];
        follower.follow(&mut later, 1.02, follow);
        assert!(later[0] <= 4, "almost gone after a second (four releases): {}", later[0]);
    }
}
