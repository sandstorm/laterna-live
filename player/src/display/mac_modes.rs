//! macOS: a display's modes through CoreGraphics; switching to the show's mode and back (`Switched`).

use core_graphics::display::{CGConfigureOption, CGDisplay, CGDisplayMode};
use laterna_core::FrameRate;
use laterna_switcher::me::refreshes;

use super::mode::{advice, pick, Mode};

/// kDisplayModeInterlacedFlag (IOKit)
const INTERLACED: u32 = 0x40;

fn mode(m: &CGDisplayMode) -> Mode {
    Mode { size: (m.width(), m.height()), pixels: (m.pixel_width(), m.pixel_height()), hz: m.refresh_rate() }
}

/// The display's modes. Not core-graphics' own all_display_modes (0.23): it frees the list and with it the modes it
/// returns, so dropping them crashes.
fn modes(id: u32) -> Vec<CGDisplayMode> {
    use core_graphics::display::{CFArrayGetCount, CFArrayGetValueAtIndex, CFRelease, CGDisplayCopyAllDisplayModes, CGDisplayModeRetain};
    use foreign_types::ForeignType;
    unsafe {
        let list = CGDisplayCopyAllDisplayModes(id, std::ptr::null());
        if list.is_null() {
            return vec![];
        }
        let modes = (0..CFArrayGetCount(list))
            .map(|i| {
                // the list's: retained, as the CGDisplayMode releases it when dropped
                let m = CFArrayGetValueAtIndex(list, i) as *mut _;
                CGDisplayModeRetain(m);
                CGDisplayMode::from_ptr(m)
            })
            .collect();
        CFRelease(list as *const _);
        modes
    }
}

/// How many modes the display has (a test: they are freed once).
#[cfg(test)]
pub fn mode_count(id: u32) -> usize {
    modes(id).iter().map(mode).count()
}

fn own(d: &CGDisplay) -> bool {
    d.is_main() || d.is_builtin()
}

/// A display switched to the show's mode; dropped, it gets its old one back.
pub struct Switched {
    id: u32,
    was: CGDisplayMode,
}

impl Drop for Switched {
    fn drop(&mut self) {
        let _ = set(self.id, &self.was);
    }
}

fn set(id: u32, m: &CGDisplayMode) -> Result<(), String> {
    let d = CGDisplay::new(id);
    let failed = |e| format!("display mode: error {}", e);
    let c = d.begin_configuration().map_err(failed)?;
    if let Err(e) = d.configure_display_with_display_mode(&c, m) {
        let _ = d.cancel_configuration(&c);
        return Err(failed(e));
    }
    d.complete_configuration(&c, CGConfigureOption::ConfigureForAppOnly).map_err(failed)
}

pub fn current(id: u32) -> Option<Mode> {
    CGDisplay::new(id).display_mode().map(|m| mode(&m))
}

/// The mode the display has and the show's; None: it has that mode already, has none that fits, or is the operator's.
fn to_switch(id: u32, size: (u64, u64), fps: FrameRate) -> Option<(CGDisplayMode, CGDisplayMode)> {
    let d = CGDisplay::new(id);
    let was = d.display_mode()?;
    if own(&d) || d.is_in_mirror_set() {
        return None;
    }
    let mut modes: Vec<CGDisplayMode> = modes(id).into_iter().filter(|m| m.io_flags() & INTERLACED == 0).collect();
    let to = modes.swap_remove(pick(&modes.iter().map(mode).collect::<Vec<_>>(), size, fps)?);
    (mode(&to) != mode(&was)).then_some((was, to))
}

/// `switch` would change the display's mode.
pub fn would_switch(id: u32, size: (u64, u64), fps: FrameRate) -> bool {
    to_switch(id, size, fps).is_some()
}

/// Switches the display to the show's mode; None: nothing to switch (`to_switch`). No ME may present to a window
/// meanwhile (`Switcher::release_windows`).
pub fn switch(id: u32, size: (u64, u64), fps: FrameRate) -> Result<Option<Switched>, String> {
    let Some((was, to)) = to_switch(id, size, fps) else { return Ok(None) };
    set(id, &to)?;
    Ok(Some(Switched { id, was }))
}

impl Switched {
    /// After `old`: dropped, the display gets the mode it had before both.
    pub fn after(mut self, mut old: Switched) -> Switched {
        if old.id == self.id {
            std::mem::swap(&mut self.was, &mut old.was);
            std::mem::forget(old);
        }
        self
    }
}

/// The operator asks for it: the display's picture as it is, at a refresh rate that fits `fps` (also their own
/// display's).
pub fn set_rate(id: u32, fps: FrameRate) -> Result<Switched, String> {
    let was = CGDisplay::new(id).display_mode().ok_or("no such display")?;
    let now = mode(&was);
    let to = modes(id)
        .into_iter()
        .filter(|m| m.io_flags() & INTERLACED == 0 && (mode(m).size, mode(m).pixels) == (now.size, now.pixels))
        .filter_map(|m| Some((refreshes(mode(&m).hz, fps)?, m)))
        .min_by_key(|(n, _)| *n)
        .ok_or(format!("it has no refresh rate for {} fps at this size", fps))?
        .1;
    set(id, &to)?;
    Ok(Switched { id, was })
}

/// What is wrong with the display now.
pub fn check(id: u32, size: (u64, u64), fps: FrameRate) -> Option<String> {
    let d = CGDisplay::new(id);
    advice(&mode(&d.display_mode()?), own(&d), d.is_in_mirror_set(), size, fps)
}
