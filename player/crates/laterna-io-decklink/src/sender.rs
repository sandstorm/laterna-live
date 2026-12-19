//! The sender thread: it schedules the frames of a group of outputs on their cards, in the order they came, so the
//! outputs stay in step and a card waiting for room never holds up the render loop.

use std::sync::mpsc::{channel, sync_channel, SyncSender};
use std::sync::Arc;
use std::thread::JoinHandle;

use parking_lot::Mutex;

use crate::ffi::{CardOutput, SendError};
use crate::output::refused;

/// What the sender thread hands back to an output.
#[derive(Default)]
pub(crate) struct Back {
    /// spent frame buffers, reused so a frame needs no new 4 MB allocation
    pub pool: Vec<Vec<u8>>,
    /// the first error, for the output's next `present`
    pub err: Option<String>,
    /// the card did not take a frame: what is still queued for it is dropped (each frame would wait for the card
    /// again and hold up the group's other outputs)
    pub failed: bool,
}

/// A packed frame for one output's card.
pub(crate) struct Frame {
    pub card: CardOutput,
    /// the spec, for messages
    pub name: String,
    pub buf: Vec<u8>,
    pub stride: usize,
    pub back: Arc<Mutex<Back>>,
}

enum Job {
    Frame(Frame),
    /// answers once every frame before it is scheduled
    Flush(std::sync::mpsc::Sender<()>),
}

/// The thread and its queue, which holds one frame per output.
pub(crate) struct Sender {
    tx: Option<SyncSender<Job>>,
    thread: Option<JoinHandle<()>>,
}

impl Sender {
    /// `outputs`: how many outputs send through it.
    pub(crate) fn new(outputs: usize) -> Sender {
        let (tx, rx) = sync_channel::<Job>(outputs.max(1));
        let thread = std::thread::Builder::new()
            .name("decklink-send".into())
            .spawn(move || {
                for job in rx {
                    match job {
                        Job::Frame(frame) => schedule(frame),
                        Job::Flush(done) => {
                            let _ = done.send(());
                        }
                    }
                }
            })
            .ok();
        Sender { tx: Some(tx), thread }
    }

    /// Queues a frame; blocks while the queue is full.
    pub(crate) fn send(&self, frame: Frame) {
        self.queue(Job::Frame(frame));
    }

    /// Waits until every frame queued so far is scheduled.
    pub(crate) fn flush(&self) {
        let (done, wait) = channel();
        self.queue(Job::Flush(done));
        let _ = wait.recv();
    }

    fn queue(&self, job: Job) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(job);
        }
    }
}

/// Hands one frame to its card (unless the card failed before) and its buffer back to the output.
fn schedule(frame: Frame) {
    let skip = frame.back.lock().failed;
    let result = if skip { Ok(()) } else { frame.card.send_packed(&frame.buf, frame.stride) };
    let mut back = frame.back.lock();
    if let Err(e) = result {
        back.failed = true;
        back.err = Some(match e {
            SendError::Stopped => format!("--decklink {}: the card stopped taking frames", frame.name),
            SendError::Refused(why) => refused(&frame.name, why, frame.card),
        });
    }
    if back.pool.len() < 3 {
        back.pool.push(frame.buf);
    }
}

impl Drop for Sender {
    fn drop(&mut self) {
        self.tx = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
