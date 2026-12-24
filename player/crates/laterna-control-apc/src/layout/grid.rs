//! Where everything is on the APC.
//!
//! The 8 × 8 pads, top to bottom (fixed: rows never move up when an ME has fewer DSKs), the columns the ME's
//! scenes (the first 8 of the bank; while Shift is held the columns 9 to 16):
//!   row 0   the bank (laterna_core::show::banks): which patches the columns are
//!   row 1   SEL (blue): the patch whose controls the faders move; a press on a pad of rows 2 to 5 selects it too
//!   row 2-3 DSK 1, DSK 2: arm / disarm the patch as that DSK (armed blinks); CUT or AUTO takes it
//!   row 4   PGM: straight on air
//!   row 5   PVW: cue
//!   row 6-7 the SEL patch's presets 1..7 and 8..14: a press recalls (on letting go), held 0.6 s or with Shift it
//!           stores; the last pads of these rows: the randomizer, and below it reset (the patch's defaults)
//! Round buttons, right from the top: ME 1, ME 2, DSK 1 AUTO and DSK 2 AUTO beside their rows, (free: a gap over what is played
//! all the time), tap tempo, CUT, AUTO (then Shift). Bottom, over the faders: that fader's value is fixed (dark), follows the beat (red) or the
//! sound (blinks; the bass, unless set otherwise), one after the other. No FTB here: a stray press must not black out the show.
//! Faders 1..8: the SEL patch's first eight sliders (numbers with a range, and colours: their hue), while Shift is
//! held its sliders 9 to 16; the ninth: the transition bar (T-bar), with Shift the ME's brightness. A fader takes over only once it reaches the current value (pickup); `ControllerView` carries
//! both. Everything lit at full brightness; a pad with nothing on shows grey, the states colour.

use std::time::Duration;

use crate::device::Button;

/// Which eight of a bank's columns, and of the SEL scene's sliders, the pads and faders have: the second while Shift is
/// held.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Half {
    #[default]
    First,
    Second,
}

impl Half {
    /// The column (0..) the leftmost pad and fader have.
    pub fn first_column(self) -> usize {
        match self {
            Half::First => 0,
            Half::Second => 8,
        }
    }
}

/// pad rows from the top
pub(super) const ROW_BANK: usize = 0;
pub(super) const ROW_SEL: usize = 1;
pub(super) const ROW_DSK: usize = 2;
pub(super) const DSK_ROWS: usize = 2;
pub(super) const ROW_PGM: usize = 4;
pub(super) const ROW_PVW: usize = 5;
pub(super) const ROW_PRESETS: usize = 6;
/// presets in each of the two rows; after them the randomizer, below it reset
pub(super) const PRESET_COLS: usize = 7;

/// the first round buttons on the right: the MEs
pub(super) const MES: u8 = 2;
/// beside their rows
pub(super) const DSK_AUTO: [Button; DSK_ROWS] = [Button::Scene(ROW_DSK as u8), Button::Scene(ROW_DSK as u8 + 1)];
/// the lowest three, in the order of the Web UI's column
pub(super) const TAP: Button = Button::Scene(5);
pub(super) const CUT: Button = Button::Scene(6);
pub(super) const AUTO: Button = Button::Scene(7);

/// a preset pad held this long stores
pub(super) const HOLD: Duration = Duration::from_millis(600);

/// The pad of a preset slot (0..): (row, column).
pub(super) fn preset_pad(slot: usize) -> (usize, usize) {
    (ROW_PRESETS + slot / PRESET_COLS, slot % PRESET_COLS)
}

/// The preset slot (0..) of a pad in the preset rows.
pub(super) fn preset_slot(row: usize, col: usize) -> usize {
    (row - ROW_PRESETS) * PRESET_COLS + col
}
