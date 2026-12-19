//! The way in and out for whatever operates a show: a `command::Command` in, a `snapshot::Snapshot` out, both through
//! a `handle::Handle`. A command that has an answer carries an `answer::RequestId`; its answer comes out in the
//! snapshot too (`answer::Answers`), and so does the DeckLink setup's question (`wizard::SetupView`).

pub mod answer;
pub mod command;
pub mod handle;
pub mod snapshot;
pub mod wizard;
