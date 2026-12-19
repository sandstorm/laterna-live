//! What a show keeps between two runs, as one value (`ShowState`): the page's arrangement of the scenes (`Layout`,
//! `MeBanks`, roles, caps, scales), the scenes' control values, presets and what they follow (`Follow`), the beat's
//! input, the MEs' brightness, what was on air, the SEL scene. A `Store` keeps it; while the show runs a `State`
//! owns it and hands the MEs what they read in every frame as a `PerFrame`. Its JSON: see `ShowState`.

mod beat;
mod follow;
mod layout;
mod lenient;
mod live;
mod per_frame;
mod scene;
mod show_state;
mod values;

pub use beat::BeatSettings;
pub use follow::{Curve, Each, Ends, Follow, Signal, BANDS, CURVES};
pub use layout::{row_name, Layout, MeBanks};
pub use live::State;
pub use per_frame::PerFrame;
pub use scene::{FrameRateCap, RenderScale, Role};
pub use show_state::{LastOn, OnAir, ShowState, VERSION};
pub use values::{for_source, Follows, Values, PRESETS, SHOW_FILE};
