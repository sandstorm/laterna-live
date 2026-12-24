//! How the rest of the show meets timelines: what they are told (`TimelineCommand`), how controllers see them
//! (`TimelineView`), where they are kept (`TimelineStore`, implemented outside).

mod command;
mod store;
mod view;

pub use command::TimelineCommand;
pub use store::TimelineStore;
pub use view::TimelineView;
