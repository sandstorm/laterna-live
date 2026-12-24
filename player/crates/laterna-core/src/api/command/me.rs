//! What an ME and its DSKs do.

use serde::{Deserialize, Serialize};

use crate::show::automix::Automix;
use crate::show::brightness::Brightness;
use laterna_show_types::ids::{DskId, SceneId};

/// What an ME does, as on an ATEM.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum MeCommand {
    /// the scene on preview (once it is loaded)
    Cue { scene: SceneId },
    /// the scene straight on air (a hot cut; preview stays)
    Program { scene: SceneId },
    /// preview and program swap at once (with the tied DSKs)
    Cut,
    /// preview dissolves over program at the ME's rate, then they swap
    Auto,
    /// the transition bar (T-bar) stands here: preview is mixed over program as far as it is moved from where it rests; at
    /// its other end the two swap, and it rests there from then on
    TransitionBar { position: crate::show::transition_bar::BarPosition },
    /// fade to black (true), or back
    FadeToBlack { on: bool },
    /// the transition rate, ±0.25 s
    RateUp,
    RateDown,
    /// a downstream key (its JSON names the DSK beside the ME: `{"me": 0, "dsk": 1, "do": …}`)
    #[serde(skip)]
    Dsk { dsk: DskId, command: DskCommand },
    /// all the ME sends out, 0..1 (kept in the show's state)
    Brightness { brightness: Brightness },
    /// the ME runs itself from now on, this way (None: off)
    Automix { automix: Option<Automix> },
    /// every background the ME shows takes the colours of the one on program (true; if that has none,
    /// of the next one that has; kept in the show's state), or each
    /// its own again
    KeepColors { on: bool },
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum DskCommand {
    /// the scene as the DSK's source
    Source { scene: SceneId },
    /// the scene as the DSK's source, armed for the next CUT or AUTO (true) or not
    Arm { scene: SceneId, armed: bool },
    /// on (true) or off air at once
    Cut { on_air: bool },
    /// fades on (true) or off at its own rate
    Auto { on_air: bool },
    /// its own rate, ±0.25 s
    RateUp,
    RateDown,
}
