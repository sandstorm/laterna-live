//! What a show keeps between two runs: the operator page's arrangement of the scenes (order, visible buttons,
//! banks, names, roles, restart on take, frame rate caps, render scales), the scenes' control values, presets and
//! what the values follow (the beat, the sound), the beat's input, the MEs' brightness, what was on program and
//! preview, and the SEL scene. One `ShowState` for the show; a `Store` keeps it, a `State` owns it while the show runs
//! and hands what the MEs read in every frame out as a `PerFrame`.
//!
//! The JSON (`<show>/state.json`; the page reads it as "layout" and sends the arrangement, `Layout`), field by field:
//! `{"version": 3, "order": [ids], "roles": {id: "key"}, "restart": {id: bool}, "cap": {id: {"fps", "blend"}},
//! "scale": {id: {"div", "dither"}}, "vis": {ME | "*": {"pvw" | "pgm" | "keyN": {id: bool}}}, "banks": {ME: …},
//! "names": {id: name}, "params": {id: {name: value}}, "presets": {id: {"1".."14": {name: value}}}, "anims": {id:
//! {name: follow}}, "animsOff": {id: {name: {mode: follow}}}, "presetAnims": {id: {"1".."14": {name: follow} |
//! null}}, "brightness": {ME: 0..1}, "on": {ME: {"pgm", "pvw"}}, "beat": {…} | null, "sel": id | null}`. A scene not
//! in "roles" is a background. A value or follow that does not parse is left out with a warning (`lenient`). A field this version does not know is kept as it is (`other`), so a newer version's
//! data survives a run of an older one.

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
