//! The Blackmagic Speed Editor (a keyboard with a jog wheel for editing) as the show carries it: its thread reports what is held,
//! pressed and turned (`SpeedEditorInput`, an `InternalCommand`), a page with the Timelines screen says which of its keys light
//! (`ShowCommand::SpeedEditorLights`) and how its wheel counts (`SpeedEditorWheel`). The page edits with it; the show only passes it
//! on (`SpeedEditorView` in the snapshot).
//!
//! What it reports is a state, not events: a page that misses a snapshot still counts every press and every step of the wheel.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

/// A key of the Speed Editor, named as printed on it (the lower label where there are two).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
pub enum SpeedEditorKey {
    SmartInsert,
    Append,
    RippleOverwrite,
    CloseUp,
    PlaceOnTop,
    SourceOverwrite,
    In,
    Out,
    TrimIn,
    TrimOut,
    Roll,
    SlipSource,
    SlipDestination,
    TransitionDuration,
    Cut,
    Dissolve,
    SmoothCut,
    Escape,
    SyncBin,
    AudioLevel,
    FullView,
    Transition,
    Split,
    Snap,
    RippleDelete,
    Source,
    Timeline,
    Shuttle,
    Jog,
    Scroll,
    Cam1,
    Cam2,
    Cam3,
    Cam4,
    Cam5,
    Cam6,
    Cam7,
    Cam8,
    Cam9,
    LiveOverwrite,
    VideoOnly,
    AudioOnly,
    StopPlay,
}

/// How the device is connected.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
pub enum SpeedEditorLink {
    Usb,
    Bluetooth,
}

/// The device's battery.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
pub struct SpeedEditorBattery {
    pub charging: bool,
    /// 0..100 %
    pub level: u8,
}

/// What the wheel reported while it counts steps, as it said it, since the show started: to measure it (Setup → Controllers).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
pub struct SpeedEditorWheelReports {
    /// its values added up
    pub sum: i64,
    /// how many it sent
    pub count: u32,
}

/// How the wheel reports: steps turned (JOG, SCRL, the edits), or where it stands (SHTL: the further from where it stood when
/// the page asked for it, the faster).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
pub enum SpeedEditorWheel {
    #[default]
    Relative,
    Absolute,
}

/// The wheel's position in `SpeedEditorWheel::Absolute`: this far is a quarter turn (90°), either way.
pub const QUARTER_TURN: i32 = 4096;

/// What the device reports, as a state: a page compares two of them.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
pub struct SpeedEditorInput {
    /// the connected device (None: none is)
    pub device: Option<String>,
    /// how it is connected (None: none is)
    pub link: Option<SpeedEditorLink>,
    /// its battery, as it last said (None: not said yet; over USB it may never)
    pub battery: Option<SpeedEditorBattery>,
    /// the keys held down now
    pub held: Vec<SpeedEditorKey>,
    /// how often each key went down since the show started (a key never pressed is not there)
    pub presses: BTreeMap<SpeedEditorKey, u32>,
    /// the degrees the wheel turned since the show started, clockwise positive (it has no end), while it counts steps
    pub jog: i64,
    /// where the wheel stands while it says where (`SpeedEditorWheel::Absolute`): from where it stood when it began to, clockwise
    /// positive, `QUARTER_TURN` a quarter turn; 0 while it counts steps
    pub shuttle: i32,
    /// the wheel's reports as it sent them while it counts steps (`jog` is what the show makes of them)
    pub reports: SpeedEditorWheelReports,
}

impl SpeedEditorInput {
    /// After the keys `held` (as the device says them, all at once): those that went down count once more.
    pub fn with_held(mut self, held: Vec<SpeedEditorKey>) -> SpeedEditorInput {
        for key in held.iter().filter(|key| !self.held.contains(key)) {
            *self.presses.entry(*key).or_default() += 1;
        }
        self.held = held;
        self
    }
}

/// A page, by a name it made up itself when it was opened (it stays the same while it is open).
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PageId(pub String);

/// The Speed Editor as a page sees it: what the device reports, which page edits with it and which keys light.
#[derive(Clone, PartialEq, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
pub struct SpeedEditorView {
    pub input: SpeedEditorInput,
    /// the page whose keys these are (None: no page has the Timelines screen open)
    pub page: Option<PageId>,
    /// the keys that light (those that have a light)
    pub lights: Vec<SpeedEditorKey>,
    /// how the page wants the wheel to report
    pub wheel: SpeedEditorWheel,
}

/// How long a page holds the Speed Editor after it said so last: it says so again and again while it has the Timelines screen.
pub const HOLDS_FOR: Duration = Duration::from_secs(3);

/// Which page edits with the Speed Editor: the one that took it last, as long as it says so.
#[derive(Clone, Debug, Default)]
pub struct SpeedEditorHolder {
    held: Option<(PageId, Vec<SpeedEditorKey>, SpeedEditorWheel, Instant)>,
}

impl SpeedEditorHolder {
    /// `page` lights `lights` and wants the wheel to report as `wheel` says; `take`: it takes the Speed Editor from another page (the
    /// operator turned to it). A page that only says it still holds it is heard if it does, or if no one does.
    pub fn light(&mut self, page: PageId, lights: Vec<SpeedEditorKey>, wheel: SpeedEditorWheel, take: bool, now: Instant) {
        let holder = self.holder(now);
        if take || holder.is_none_or(|held| *held == page) {
            self.held = Some((page, lights, wheel, now));
        }
    }

    fn holder(&self, now: Instant) -> Option<&PageId> {
        let (page, _, _, said) = self.held.as_ref()?;
        (now.duration_since(*said) < HOLDS_FOR).then_some(page)
    }

    /// What pages see at `now`, with what the device reports. Without a page the wheel counts steps.
    pub fn view(&self, input: &SpeedEditorInput, now: Instant) -> SpeedEditorView {
        match self.held.as_ref().filter(|_| self.holder(now).is_some()) {
            Some((page, lights, wheel, _)) => SpeedEditorView { input: input.clone(), page: Some(page.clone()), lights: lights.clone(), wheel: *wheel },
            None => SpeedEditorView { input: input.clone(), ..SpeedEditorView::default() },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use SpeedEditorKey::*;

    #[test]
    fn a_key_that_goes_down_counts_once() {
        let input = SpeedEditorInput::default().with_held(vec![TrimIn]).with_held(vec![TrimIn, Cut]).with_held(vec![]).with_held(vec![Cut]);
        assert_eq!(input.presses, BTreeMap::from([(TrimIn, 1), (Cut, 2)]));
        assert_eq!(input.held, [Cut]);
    }

    #[test]
    fn the_page_that_took_it_holds_it_while_it_says_so() {
        let (now, a, b) = (Instant::now(), PageId("a".into()), PageId("b".into()));
        let mut holder = SpeedEditorHolder::default();
        let input = SpeedEditorInput::default();
        let relative = SpeedEditorWheel::Relative;
        holder.light(a.clone(), vec![Snap], relative, false, now);
        holder.light(b.clone(), vec![Cut], relative, false, now);
        assert_eq!(holder.view(&input, now).page, Some(a.clone()), "b only says it is there");
        holder.light(b.clone(), vec![Cut], SpeedEditorWheel::Absolute, true, now);
        assert_eq!((holder.view(&input, now).lights, holder.view(&input, now).wheel), (vec![Cut], SpeedEditorWheel::Absolute), "b took it");
        assert_eq!(holder.view(&input, now + HOLDS_FOR), SpeedEditorView::default(), "b is gone: dark, the wheel counts steps");
        holder.light(a.clone(), vec![], relative, false, now + HOLDS_FOR);
        assert_eq!(holder.view(&input, now + HOLDS_FOR).page, Some(a));
    }
}
