//! The engine that plays a `laterna_core` show: the show `clock`, a thread per scene's `source`, a thread per `me`
//! that mixes, keys and sends its feeds to `outputs`, one that draws the `multiview` and sends it to others, and the
//! `switcher`'s thread that carries out every `Command` and publishes the `Snapshot`. `show`: the show while it runs;
//! `sound`: its songs, heard; `scene_view`: the 3D view of a clip with a camera, apart from the MEs; `render`: the mixer, the multiview's picture, GPU timers, lines over a picture, the
//! test picture; `testing`: test sources, a show of them, recording outputs.

pub mod clock;
pub mod me;
pub mod multiview;
pub mod outputs;
pub mod render;
pub mod scene_view;
pub mod show;
pub mod sound;
pub mod source;
pub mod switcher;
pub mod testing;
pub mod timing;
