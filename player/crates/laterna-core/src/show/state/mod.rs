//! What a show keeps between two runs, as one value of parts (`ShowState`): the grid's layout (`Arrangement`: order,
//! `Buttons`, `MeBanks`), how each scene is set up (`SceneLook`), each scene's controls (`SceneControls`: values,
//! animations, presets), each ME as it was left (`MeOnAir`, laterna-show-mixing), the SEL scene, the beat's input, the `SoundOutputs`,
//! where each timeline was, the linked `SongFolders`, the music player's `Playlist` (it and the `SoundOutputs`: laterna-show-music). A `Store` keeps it;
//! while the show runs a `State` owns it, changes what an operator sets by a `SettingsCommand`, keeps what the other parts
//! hand it (`keep_…`), and hands the MEs what they read in every frame as a `PerFrame`.

mod arrangement;
mod beat;
mod buttons;
mod lenient;
mod live;
mod per_frame;
mod scene_controls;
mod scene_look;
mod settings_command;
mod show_state;
mod song_folders;

pub use arrangement::{Arrangement, MeBanks};
pub use beat::{BeatSettings, SoundSettings};
pub use buttons::{ButtonScope, Buttons, Row};
pub use live::State;
pub use per_frame::PerFrame;
pub use scene_controls::SceneControls;
pub use scene_look::{AudioGain, FrameRateCap, RenderScale, Role, SceneLook};
pub use settings_command::SettingsCommand;
pub use show_state::{ShowState, VERSION};
pub use song_folders::SongFolders;
