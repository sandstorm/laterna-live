//! `FolderStore`: the show's state as laterna-core's `Store`. `save` hands the state to the store's own thread and
//! returns; the thread writes it half a second after the last change (at most two seconds after the first one not yet
//! written). `flush`, and dropping the store, write what is left.

use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::time::{Duration, Instant};

use laterna_core::ports::Store;
use laterna_core::show::state::ShowState;

use crate::state_file::{load, STATE};
use crate::write_json;

/// Quiet this long after a change: written.
const QUIET: Duration = Duration::from_millis(500);
/// Changes that never stop for that long: written after this.
const AT_MOST: Duration = Duration::from_secs(2);

enum Message {
    Save(Box<ShowState>),
    Flush(SyncSender<()>),
}

/// The state of the show in `root`.
pub struct FolderStore {
    root: PathBuf,
    /// None once dropped: the thread then writes what is left and ends.
    to_writer: Option<Sender<Message>>,
    writer: Option<std::thread::JoinHandle<()>>,
}

impl FolderStore {
    pub fn open(root: PathBuf) -> FolderStore {
        let (to_writer, messages) = channel::<Message>();
        let file = root.join(STATE);
        let writer = std::thread::Builder::new().name("state".into()).spawn(move || Writer::new(file).run(messages)).expect("the state's thread");
        FolderStore { root, to_writer: Some(to_writer), writer: Some(writer) }
    }

    fn send(&self, message: Message) {
        if let Some(to_writer) = &self.to_writer {
            let _ = to_writer.send(message);
        }
    }
}

impl Store for FolderStore {
    fn load(&self) -> Result<ShowState, String> {
        Ok(load(&self.root))
    }

    fn save(&self, state: &ShowState) {
        self.send(Message::Save(Box::new(state.clone())));
    }

    fn flush(&self) {
        let (done, wait) = std::sync::mpsc::sync_channel(1);
        self.send(Message::Flush(done));
        let _ = wait.recv();
    }
}

impl Drop for FolderStore {
    fn drop(&mut self) {
        self.to_writer = None;
        if let Some(writer) = self.writer.take() {
            let _ = writer.join();
        }
    }
}

/// A state not yet written, and when it changed.
struct Pending {
    state: Box<ShowState>,
    first_change: Instant,
    last_change: Instant,
}

impl Pending {
    fn due(&self) -> Instant {
        (self.last_change + QUIET).min(self.first_change + AT_MOST)
    }
}

/// The store's thread: collects saves, writes once they are due.
struct Writer {
    file: PathBuf,
    pending: Option<Pending>,
    written: Option<Box<ShowState>>,
}

impl Writer {
    fn new(file: PathBuf) -> Writer {
        Writer { file, pending: None, written: None }
    }

    fn run(mut self, messages: Receiver<Message>) {
        loop {
            let message = match &self.pending {
                None => messages.recv().map_err(|_| RecvTimeoutError::Disconnected),
                Some(pending) => messages.recv_timeout(pending.due().saturating_duration_since(Instant::now())),
            };
            match message {
                Ok(Message::Save(state)) => self.keep(state),
                Ok(Message::Flush(done)) => {
                    self.write();
                    let _ = done.send(());
                }
                Err(RecvTimeoutError::Timeout) => self.write(),
                Err(RecvTimeoutError::Disconnected) => return self.write(),
            }
        }
    }

    fn keep(&mut self, state: Box<ShowState>) {
        let now = Instant::now();
        let first_change = self.pending.as_ref().map_or(now, |p| p.first_change);
        self.pending = Some(Pending { state, first_change, last_change: now });
    }

    /// The pending state, unless it is what was written last.
    fn write(&mut self) {
        let Some(Pending { state, .. }) = self.pending.take() else { return };
        if self.written.as_ref() == Some(&state) {
            return;
        }
        if let Err(e) = write_json(&self.file, &state.to_json()) {
            log::warn!("{}", e);
        }
        self.written = Some(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laterna_core::api::command::SceneId;
    use laterna_core::show::state::Arrangement;
    use serde_json::{json, Value};
    use std::path::Path;

    fn read(f: &Path) -> Value {
        serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
    }

    /// Saves from several threads: written once things are quiet, whole at any time, the last one; no temporary file
    /// stays. Dropping the store writes what is left.
    #[test]
    fn saved_whole_and_later() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path().to_path_buf();
        let file = r.join(STATE);
        let store = FolderStore::open(r.clone());
        let state = |o: String| ShowState::default().with_arrangement(Arrangement { order: vec![SceneId(o)], ..Default::default() });
        store.save(&state("first".into()));
        assert!(!file.exists(), "not at once");
        std::thread::sleep(QUIET + Duration::from_millis(300));
        assert_eq!(read(&file)["arrangement"]["order"], json!(["first"]), "once quiet");
        std::thread::scope(|s| {
            for t in 0..4 {
                let (store, file) = (&store, &file);
                s.spawn(move || {
                    for k in 0..50 {
                        store.save(&state(format!("{}-{}", t, k)));
                        read(file);
                    }
                });
            }
        });
        store.save(&state("last".into()));
        store.flush();
        assert_eq!(read(&file)["arrangement"]["order"], json!(["last"]));
        store.save(&state("at the end".into()));
        drop(store);
        assert_eq!(read(&file)["arrangement"]["order"], json!(["at the end"]));
        let left: Vec<_> = std::fs::read_dir(&r).unwrap().flatten().map(|d| d.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".tmp")).collect();
        assert!(left.is_empty(), "{:?}", left);
    }

    /// Changes that never pause are written all the same.
    #[test]
    fn written_while_changing() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join(STATE);
        let store = FolderStore::open(root.path().to_path_buf());
        let t = Instant::now();
        while !file.exists() && t.elapsed() < AT_MOST * 2 {
            store.save(&ShowState::default().with_selected(Some(SceneId(format!("{:?}", t.elapsed())))));
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(file.exists());
    }
}
