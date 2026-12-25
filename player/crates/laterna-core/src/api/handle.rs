//! One way in, one way out: a controller holds a `SwitcherHandle`, sends `Command`s with it (never blocks; the
//! show's own parts send `InternalCommand`s the same way) and reads the last published `Snapshot` (no lock). Whatever plays the show holds the `CommandInbox`: it takes the commands and
//! publishes.

use std::sync::Arc;
use std::sync::mpsc::{channel, Receiver, Sender, TryIter};

use arc_swap::ArcSwap;

use crate::api::command::Inbound;
use crate::api::snapshot::Snapshot;

#[derive(Clone)]
pub struct SwitcherHandle {
    commands: Sender<Inbound>,
    published: Arc<ArcSwap<Snapshot>>,
}

impl SwitcherHandle {
    pub fn send(&self, c: impl Into<Inbound>) {
        // (the inbox is gone: nobody listens any more)
        let _ = self.commands.send(c.into());
    }

    pub fn snapshot(&self) -> Arc<Snapshot> {
        self.published.load_full()
    }
}

/// The side that plays the show.
pub struct CommandInbox {
    commands: Receiver<Inbound>,
    handle: SwitcherHandle,
}

/// A new pair; the snapshot is empty until the first `publish`.
pub fn pair() -> (SwitcherHandle, CommandInbox) {
    let (tx, rx) = channel();
    let handle = SwitcherHandle { commands: tx, published: Default::default() };
    (handle.clone(), CommandInbox { commands: rx, handle })
}

impl CommandInbox {
    /// The next command, waiting for it at most `d`.
    pub fn wait(&self, d: std::time::Duration) -> Option<Inbound> {
        self.commands.recv_timeout(d).ok()
    }

    /// The commands sent since the last call.
    pub fn commands(&self) -> TryIter<'_, Inbound> {
        self.commands.try_iter()
    }

    pub fn publish(&self, s: Snapshot) {
        self.handle.published.store(Arc::new(s));
    }

    /// Another handle.
    pub fn handle(&self) -> SwitcherHandle {
        self.handle.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::command::Command;
    use laterna_show_mixing::MeCommand;
    use laterna_show_types::ids::MeId;

    #[test]
    fn commands_in_snapshots_out() {
        let (h, owner) = pair();
        assert!(h.snapshot().mes.is_empty());
        let other = h.clone();
        std::thread::spawn(move || other.send(Command::Me(MeId(0), MeCommand::Cut))).join().unwrap();
        h.send(Command::Me(MeId(0), MeCommand::Auto));
        assert_eq!(owner.commands().collect::<Vec<_>>(), [Command::Me(MeId(0), MeCommand::Cut).into(), Command::Me(MeId(0), MeCommand::Auto).into()]);
        owner.publish(Snapshot { active_me: MeId(1), ..Default::default() });
        assert_eq!(h.snapshot().active_me, MeId(1));
        drop(owner);
        h.send(Command::Me(MeId(0), MeCommand::Cut));
    }
}
