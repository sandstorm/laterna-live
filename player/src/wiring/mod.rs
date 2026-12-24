//! The show put together from its parts: the show's config and the switcher started (`run_switcher`), the ports it gets
//! (`output_factory`: DeckLink and Syphon; `source_loader` with `source_kinds`: the three source crates; `show_folder`), what
//! runs beside it (`controllers`: the Web UI, editor, APC, Speed Editor, sound input and thumbnails; `beat_listener`;
//! `setup_folder`: the disk for Setup), and the devices listed (`decklink`, `devices`).

pub mod beat_listener;
pub mod controllers;
pub mod decklink;
pub mod devices;
pub mod output_factory;
pub mod run_switcher;
pub mod setup_folder;
pub mod show_folder;
pub mod source_kinds;
pub mod source_loader;
