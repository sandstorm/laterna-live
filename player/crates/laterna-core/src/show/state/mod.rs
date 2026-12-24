//! What a show keeps between two runs, as one value of parts (`ShowState`): the grid's layout (`Arrangement`: order,
//! `Buttons`, `MeBanks`), how each scene is set up (`SceneLook`), each scene's controls (`SceneControls`: values,
//! `Animation`s, `Preset`s), each ME as it was left (`MeOnAir`), the SEL scene, the beat's input, the `SoundOutputs`,
//! where each timeline was, the linked `SongFolders`, the `Music` player. A `Store` keeps it;
//! while the show runs a `State` owns it and hands the MEs what they read in every frame as a `PerFrame`.

mod arrangement;
mod beat;
mod buttons;
mod lenient;
mod live;
mod music;
mod on_air;
mod per_frame;
mod scene_controls;
mod scene_look;
mod show_state;
mod song_folders;
mod sound_outputs;

pub use laterna_show_types::controls::*;
pub use laterna_show_types::sound::*;
pub use arrangement::{Arrangement, MeBanks};
pub use beat::{BeatSettings, SoundSettings};
pub use buttons::{ButtonScope, Buttons, Row};
pub use live::State;
pub use music::{AfterSong, Music, MusicSong, MusicSongId, MUSIC_FOLDER};
pub use on_air::{MeOnAir, OnAir};
pub use per_frame::PerFrame;
pub use scene_controls::SceneControls;
pub use scene_look::{AudioGain, FrameRateCap, RenderScale, Role, SceneLook};
pub use show_state::{ShowState, VERSION};
pub use song_folders::SongFolders;
pub use sound_outputs::{SoundOutput, SoundOutputs, SoundRole};
