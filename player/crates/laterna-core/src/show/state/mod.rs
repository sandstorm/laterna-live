//! What a show keeps between two runs, as one value (`ShowState`): the page's arrangement of the scenes (`Arrangement`,
//! `MeBanks`, roles, caps, scales), the scenes' control values, presets and what moves them (`Animation`), the beat's
//! input, the MEs' brightness, what was on air, the SEL scene. A `Store` keeps it; while the show runs a `State`
//! owns it and hands the MEs what they read in every frame as a `PerFrame`. Its JSON: see `ShowState`.

mod animation;
mod beat;
mod arrangement;
mod lenient;
mod live;
mod per_frame;
mod scene;
mod show_state;
mod values;

pub use animation::{Animation, AnimationJson, Band, Curve, Each, EachJson, End, Ends, Signal, PICKED_CURVES};
pub use beat::BeatSettings;
pub use arrangement::{row_name, Arrangement, MeBanks};
pub use live::State;
pub use per_frame::PerFrame;
pub use scene::{FrameRateCap, RenderScale, Role};
pub use show_state::{OnAir, ShowState, VERSION};
pub use values::{for_source, Animations, Values, PRESETS, SHOW_FILE};
