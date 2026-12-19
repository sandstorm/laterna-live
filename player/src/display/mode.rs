//! Display modes: what a display runs at, the mode a show wants, and what is wrong with a display for it.

use laterna_core::FrameRate;
use laterna_switcher::me::refreshes;

/// A display mode: points, pixels (more than the points: scaled, "HiDPI") and refresh rate (0: unknown).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mode {
    pub size: (u64, u64),
    pub pixels: (u64, u64),
    pub hz: f64,
}

impl std::fmt::Display for Mode {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} × {}", self.pixels.0, self.pixels.1)?;
        if self.hz > 0.0 {
            write!(f, " at {} Hz", rate(self.hz))?;
        }
        if self.pixels != self.size {
            write!(f, ", scaled")?;
        }
        Ok(())
    }
}

/// "50", "59.94"
pub(super) fn rate(hz: f64) -> String {
    let r = (hz * 100.0).round() / 100.0;
    format!("{}", r)
}

/// The size an output's display should have: full HD, or the ME's if that is larger.
pub fn wanted_size((w, h): (i32, i32)) -> (u64, u64) {
    if w > 1920 || h > 1080 { (w as u64, h as u64) } else { (1920, 1080) }
}

/// The mode for a show at `fps`: that size without scaling, a frame lasting the fewest whole refreshes, the rate
/// closest to the show's.
pub(super) fn pick(modes: &[Mode], size: (u64, u64), fps: FrameRate) -> Option<usize> {
    let mut fit: Vec<(u32, f64, usize)> = modes
        .iter()
        .enumerate()
        .filter(|(_, m)| m.size == size && m.pixels == size)
        .filter_map(|(i, m)| refreshes(m.hz, fps).map(|n| (n, (m.hz - n as f64 * fps.fps()).abs(), i)))
        .collect();
    fit.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    fit.first().map(|f| f.2)
}

/// What is wrong with the display for a show at `fps`. `own`: the operator's display (only its rate counts).
pub(super) fn advice(m: &Mode, own: bool, mirrored: bool, size: (u64, u64), fps: FrameRate) -> Option<String> {
    let mut v = vec![];
    if m.hz > 0.0 && refreshes(m.hz, fps).is_none() {
        v.push(format!("it refreshes at {} Hz, the show is set to {} fps: set it to {} Hz", rate(m.hz), fps, fps));
    }
    if !own {
        if m.pixels != m.size {
            v.push(format!("it is scaled (HiDPI): set it to {} × {} without scaling", size.0, size.1));
        } else if m.pixels != size {
            v.push(format!("it runs at {} × {}, not {} × {}", m.pixels.0, m.pixels.1, size.0, size.1));
        }
    }
    if mirrored {
        v.push("it is mirrored: extend the displays instead".into());
    }
    (!v.is_empty()).then(|| v.join("; "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(fps: f64) -> FrameRate {
        FrameRate::from_fps(fps).unwrap()
    }

    fn m(size: (u64, u64), k: u64, hz: f64) -> Mode {
        Mode { size, pixels: (size.0 * k, size.1 * k), hz }
    }
    const HD: (u64, u64) = (1920, 1080);

    #[test]
    fn picks_the_shows_mode() {
        let modes = [m(HD, 2, 50.0), m((3840, 2160), 1, 50.0), m(HD, 1, 60.0), m(HD, 1, 59.94), m(HD, 1, 100.0), m(HD, 1, 50.0), m((1280, 720), 1, 50.0)];
        assert_eq!(pick(&modes, HD, r(50.0)), Some(5), "not scaled, not twice the rate");
        assert_eq!(pick(&modes, HD, r(60.0)), Some(2));
        assert_eq!(pick(&modes, HD, r(59.94)), Some(3));
        assert_eq!(pick(&modes, HD, r(30.0)), Some(2), "each frame twice");
        assert_eq!(pick(&modes, HD, r(24.0)), None);
        assert_eq!(pick(&modes, wanted_size((3840, 2160)), r(50.0)), Some(1));
        assert_eq!(wanted_size((768, 256)), HD, "a wall's processor gets full HD");
    }

    #[test]
    fn says_what_is_wrong() {
        assert_eq!(advice(&m(HD, 1, 50.0), false, false, HD, r(50.0)), None);
        assert_eq!(advice(&m(HD, 1, 59.94), false, false, HD, r(60.0)), None);
        assert!(advice(&m(HD, 1, 60.0), false, false, HD, r(50.0)).unwrap().contains("60 Hz, the show is set to 50 fps"));
        assert!(advice(&m(HD, 2, 50.0), false, false, HD, r(50.0)).unwrap().contains("scaled"));
        assert!(advice(&m((1280, 720), 1, 50.0), false, false, HD, r(50.0)).unwrap().contains("1280 × 720, not 1920 × 1080"));
        assert!(advice(&m(HD, 1, 50.0), false, true, HD, r(50.0)).unwrap().contains("mirrored"));
        // a laptop's own display: its size is the operator's matter, its rate may be unknown
        assert_eq!(advice(&m((1728, 1117), 2, 0.0), true, false, HD, r(50.0)), None);
        assert!(advice(&m((1728, 1117), 2, 120.0), true, false, HD, r(50.0)).is_some());
        assert_eq!(m(HD, 2, 59.94006).to_string(), "3840 × 2160 at 59.94 Hz, scaled");
    }
}
