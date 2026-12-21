//! `DelayedWriter`: JSON files written on a thread of their own, each two seconds after its last change (at most ten seconds
//! after the first one not yet written): a fader in hand or a timeline being edited does not write again and again. `save` returns at once; `flush`, and dropping the writer, write what is
//! left.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::write_json;

/// Quiet this long after a change: written.
pub(crate) const QUIET: Duration = Duration::from_secs(2);
/// Changes that never stop for that long: written after this.
pub(crate) const AT_MOST: Duration = Duration::from_secs(10);

enum Message<T> {
    Save(PathBuf, Box<T>),
    Flush(SyncSender<()>),
}

/// Writes values of `T`, each to its file.
pub(crate) struct DelayedWriter<T> {
    /// None once dropped: the thread then writes what is left and ends.
    to_thread: Option<Sender<Message<T>>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl<T: PartialEq + Send + 'static> DelayedWriter<T> {
    /// `name`: the thread's; `to_json`: a value as its file holds it (called on the thread).
    pub(crate) fn start(name: &str, to_json: fn(&T) -> Value) -> DelayedWriter<T> {
        let (to_thread, messages) = channel();
        let files = Files { to_json, pending: HashMap::new(), written: HashMap::new() };
        let thread = std::thread::Builder::new().name(name.into()).spawn(move || files.run(messages)).expect("a writer's thread");
        DelayedWriter { to_thread: Some(to_thread), thread: Some(thread) }
    }

    pub(crate) fn save(&self, file: PathBuf, value: T) {
        self.send(Message::Save(file, Box::new(value)));
    }

    /// Returns once everything given to `save` is written.
    pub(crate) fn flush(&self) {
        let (done, wait) = std::sync::mpsc::sync_channel(1);
        self.send(Message::Flush(done));
        let _ = wait.recv();
    }

    fn send(&self, message: Message<T>) {
        if let Some(to_thread) = &self.to_thread {
            let _ = to_thread.send(message);
        }
    }
}

impl<T> Drop for DelayedWriter<T> {
    fn drop(&mut self) {
        self.to_thread = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// A value not yet written, and when it changed.
struct Pending<T> {
    value: Box<T>,
    first_change: Instant,
    last_change: Instant,
}

impl<T> Pending<T> {
    fn due(&self) -> Instant {
        (self.last_change + QUIET).min(self.first_change + AT_MOST)
    }
}

/// The thread's side: collects saves, writes each file once it is due.
struct Files<T> {
    to_json: fn(&T) -> Value,
    pending: HashMap<PathBuf, Pending<T>>,
    written: HashMap<PathBuf, Box<T>>,
}

impl<T: PartialEq> Files<T> {
    fn run(mut self, messages: Receiver<Message<T>>) {
        loop {
            let message = match self.pending.values().map(Pending::due).min() {
                None => messages.recv().map_err(|_| RecvTimeoutError::Disconnected),
                Some(due) => messages.recv_timeout(due.saturating_duration_since(Instant::now())),
            };
            match message {
                Ok(Message::Save(file, value)) => self.keep(file, value),
                Ok(Message::Flush(done)) => {
                    self.write(|_| true);
                    let _ = done.send(());
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return self.write(|_| true),
            }
            // (also after a save: changes to one file must not hold up another's)
            let now = Instant::now();
            self.write(|pending| pending.due() <= now);
        }
    }

    fn keep(&mut self, file: PathBuf, value: Box<T>) {
        let now = Instant::now();
        let first_change = self.pending.get(&file).map_or(now, |pending| pending.first_change);
        self.pending.insert(file, Pending { value, first_change, last_change: now });
    }

    /// The pending values that are `due`, but for those that are what was written last.
    fn write(&mut self, due: impl Fn(&Pending<T>) -> bool) {
        let files: Vec<PathBuf> = self.pending.iter().filter(|(_, pending)| due(pending)).map(|(file, _)| file.clone()).collect();
        for file in files {
            let Some(Pending { value, .. }) = self.pending.remove(&file) else { continue };
            if self.written.get(&file) == Some(&value) {
                continue;
            }
            match write_json(&file, &(self.to_json)(&value)) {
                Ok(()) => {
                    self.written.insert(file, value);
                }
                Err(e) => log::warn!("{}", e),
            }
        }
    }
}
