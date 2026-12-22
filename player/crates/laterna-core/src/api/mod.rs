//! The way in and out for whatever operates a show: a `command::Command` in (as Rust or JSON: `command_json`), a `snapshot::Snapshot` out, both through
//! a `handle::SwitcherHandle`; every ME's part of the snapshot is a `me_view::MeView`, every timeline's a `timeline_view::TimelineView`, the music player's a `music_view::MusicView`, a render started from Setup a `render_job::RenderJobView`, the 3D view of a clip a `scene_view::ScenePicture`, the Speed Editor a `speed_editor::SpeedEditorView`. A command that has an answer carries an `answer::RequestId`; its answer comes out in the
//! snapshot too (`answer::Answers`), and so does the DeckLink setup's question (`wizard::WizardView`).

pub mod answer;
pub mod command;
pub mod command_json;
pub mod handle;
pub mod me_view;
pub mod music_view;
pub mod render_job;
pub mod scene_view;
pub mod snapshot;
pub mod song_view;
pub mod speed_editor;
pub mod timeline_view;
pub mod wizard;
