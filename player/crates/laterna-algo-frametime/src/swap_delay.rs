//! How long after the display's refresh the window's frame is swapped. The window's queue may be full and free a buffer
//! only some ms after the refresh is announced; the swap would wait for it with ANGLE's lock (and so every patch). The
//! same time waited before the swap costs nothing.

#[derive(Default)]
pub struct SwapDelay {
    /// seconds to wait before the swap
    s: f64,
    /// so many swaps in a row have waited (a single one is no sign of a full queue)
    slow: u32,
}

impl SwapDelay {
    /// Seconds to sleep before the next swap.
    pub fn delay(&self) -> f64 {
        self.s
    }

    /// A swap took `waited` seconds; `refresh`: the display's period.
    pub fn swapped(&mut self, waited: f64, refresh: f64) {
        if waited < 0.001 {
            self.slow = 0;
            // back slowly, to find out when it is no longer needed
            self.s = (self.s - 0.000_01).max(0.0);
            return;
        }
        self.slow += 1;
        if self.slow >= 3 {
            // the rest of the period is for a late frame
            self.s = (self.s + waited).min(0.6 * refresh);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swaps_later_when_the_queue_is_full() {
        let mut d = SwapDelay::default();
        d.swapped(0.030, 0.02);
        d.swapped(0.0002, 0.02);
        assert_eq!(d.s, 0.0, "a single slow swap changes nothing");
        // a buffer comes free 7 ms after the refresh
        let mut waits = 0;
        for _ in 0..200 {
            let w = (0.007 - d.s).max(0.0) + 0.0002;
            waits += (w > 0.001) as u32;
            d.swapped(w, 0.02);
        }
        assert!(waits <= 10, "{} of 200 swaps waited", waits);
        for _ in 0..10 {
            d.swapped(0.02, 0.02);
        }
        assert!(d.s <= 0.012 + 1e-9, "never the whole period");
        for _ in 0..1500 {
            d.swapped(0.0002, 0.02);
        }
        assert_eq!(d.s, 0.0);
    }
}
