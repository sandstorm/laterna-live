//! How long after the display's refresh the window's frame is swapped. The window's queue may be full and free a buffer
//! only some ms after the refresh is announced; the swap would wait for it with ANGLE's lock (and so every patch). The
//! same time waited before the swap costs nothing.

use std::time::Duration;

/// A swap that waited less than this did not wait for a buffer.
const QUICK: Duration = Duration::from_millis(1);
/// How fast the delay goes back while swaps are quick.
const BACK: Duration = Duration::from_micros(10);

#[derive(Default)]
pub struct SwapDelay {
    /// to wait before the swap
    delay: Duration,
    /// so many swaps in a row have waited (a single one is no sign of a full queue)
    slow: u32,
}

impl SwapDelay {
    /// How long to sleep before the next swap.
    pub fn delay(&self) -> Duration {
        self.delay
    }

    /// A swap waited this long; `refresh`: the display's period.
    pub fn swapped(&mut self, waited: Duration, refresh: Duration) {
        if waited < QUICK {
            self.slow = 0;
            // back slowly, to find out when it is no longer needed
            self.delay = self.delay.saturating_sub(BACK);
            return;
        }
        self.slow += 1;
        if self.slow >= 3 {
            // the rest of the period is for a late frame
            self.delay = (self.delay + waited).min(refresh.mul_f64(0.6));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(v: f64) -> Duration {
        Duration::from_secs_f64(v / 1000.0)
    }

    #[test]
    fn swaps_later_when_the_queue_is_full() {
        let refresh = ms(20.0);
        let mut d = SwapDelay::default();
        d.swapped(ms(30.0), refresh);
        d.swapped(ms(0.2), refresh);
        assert_eq!(d.delay, Duration::ZERO, "a single slow swap changes nothing");
        // a buffer comes free 7 ms after the refresh
        let mut waits = 0;
        for _ in 0..200 {
            let w = ms(7.0).saturating_sub(d.delay) + ms(0.2);
            waits += (w > QUICK) as u32;
            d.swapped(w, refresh);
        }
        assert!(waits <= 10, "{} of 200 swaps waited", waits);
        for _ in 0..10 {
            d.swapped(refresh, refresh);
        }
        assert!(d.delay <= ms(12.0), "never the whole period");
        for _ in 0..1500 {
            d.swapped(ms(0.2), refresh);
        }
        assert_eq!(d.delay, Duration::ZERO);
    }
}
