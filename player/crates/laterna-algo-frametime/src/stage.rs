//! The stages a frame of an ME (sources mixed into outputs) goes through, and the time spent in each. Idle stages
//! (waiting for the show clock, the next frame or the display's refresh) are time the ME has to spare, not cost.

use std::time::Duration;

/// One stage of a frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    /// waiting for the show clock's tick (an ME that follows it)
    Clock,
    /// waiting for this thread's turn on the GPU (serialized GL: the other MEs and sources render meanwhile)
    Turn,
    /// commands (cue, take, values) and transitions
    Commands,
    /// patches that finished loading put in place, the sources asked for their next frame
    Sources,
    /// the PGM / PVW mix and the key layers into every feed that is used
    Compose,
    /// DeckLink, Syphon, PNG (a DeckLink card's full queue paces the ME here)
    Outputs,
    /// the output window's swap: with vsync nearly all of it waits for the display's next refresh
    Window,
    /// the copy for the multiview
    Multiview,
    /// sleeping until the next frame is due (the ME paces itself)
    Pace,
}

pub const STAGES: usize = 9;

impl Stage {
    pub const ALL: [Stage; STAGES] = [
        Stage::Clock,
        Stage::Turn,
        Stage::Commands,
        Stage::Sources,
        Stage::Compose,
        Stage::Outputs,
        Stage::Window,
        Stage::Multiview,
        Stage::Pace,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Stage::Clock => "clock",
            Stage::Turn => "gpu turn",
            Stage::Commands => "commands",
            Stage::Sources => "sources",
            Stage::Compose => "mix",
            Stage::Outputs => "outputs",
            Stage::Window => "window",
            Stage::Multiview => "multiview",
            Stage::Pace => "pace",
        }
    }

    /// Spare time, not work.
    pub fn idle(self) -> bool {
        matches!(self, Stage::Clock | Stage::Window | Stage::Pace)
    }
}

/// The time per stage.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Times(pub [Duration; STAGES]);

impl Times {
    pub fn get(&self, s: Stage) -> Duration {
        self.0[s as usize]
    }
    /// The stages that are work (not idle), summed.
    pub fn work(&self) -> Duration {
        Stage::ALL.iter().filter(|s| !s.idle()).map(|s| self.get(*s)).sum()
    }
}

/// "sources 3.1, mix 1.2, …" (ms; the stages over 0.05 ms).
pub fn describe(t: &Times) -> String {
    let shown = Stage::ALL.iter().filter(|s| t.get(**s) >= Duration::from_micros(50));
    let parts: Vec<String> = shown.map(|s| format!("{} {:.1}", s.name(), t.get(*s).as_secs_f64() * 1000.0)).collect();
    parts.join(", ")
}
