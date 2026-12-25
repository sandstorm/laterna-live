//! Starting the multiview's thread, and what the switcher holds of it: `MultiviewHandle` and its commands (`Cmd`).

use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::{channel, Sender};

use arc_swap::ArcSwap;
use laterna_base_gl::ShareGroup;
use laterna_core::api::handle::SwitcherHandle;
use laterna_core::api::snapshot::MultiviewView;
use laterna_core::show::routing::route::Route;

use crate::clock::{Clock, FrameRate};
use crate::frames::Frames;
use crate::outputs::{OutputPorts, OutputsCmd, Presenter};
use super::thread::MultiviewThread;

/// What the multiview shows and where it goes.
pub struct MultiviewSettings {
    /// the MEs' frames, in the show's order
    pub frames: Vec<Arc<Frames>>,
    /// its outputs
    pub routes: Vec<Route>,
    pub ports: OutputPorts,
    pub clock: Arc<Clock>,
    pub frame_rate: FrameRate,
    /// where the snapshot it draws comes from
    pub show: SwitcherHandle,
}

/// The multiview as it was drawn once: RGBA, the top row first.
pub struct Captured {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// What the switcher tells the multiview.
pub(crate) enum Cmd {
    /// an ME was started again: the MEs' frames now
    Frames(Vec<Arc<Frames>>),
    /// the show runs at another rate
    FrameRate(FrameRate),
    /// the next picture goes here too
    Capture(Sender<Captured>),
    Quit,
}

/// The switcher's side of the thread; dropping it ends the thread.
pub struct MultiviewHandle {
    /// how its outputs are, swapped whole once a frame
    pub(super) views: Arc<ArcSwap<MultiviewView>>,
    /// how far the thread got, for the watchdog
    pub(super) mark: Arc<AtomicU64>,
    commands: Sender<Cmd>,
    outputs: Sender<OutputsCmd>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl MultiviewHandle {
    pub fn view(&self) -> MultiviewView {
        (*self.views.load_full()).clone()
    }

    pub(crate) fn send(&self, command: Cmd) {
        let _ = self.commands.send(command);
    }

    pub(crate) fn sender(&self) -> Sender<Cmd> {
        self.commands.clone()
    }

    /// Its outputs, for the threads that apply routings.
    pub fn presenter(&self) -> Presenter {
        Presenter { me: None, commands: self.outputs.clone() }
    }

    pub(crate) fn mark(&self) -> Arc<AtomicU64> {
        self.mark.clone()
    }
}

impl Drop for MultiviewHandle {
    fn drop(&mut self) {
        let _ = self.commands.send(Cmd::Quit);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Starts the thread; returns once its context and outputs exist (or failed).
pub fn start(group: ShareGroup, settings: MultiviewSettings) -> Result<MultiviewHandle, String> {
    let (commands, received) = channel();
    let (outputs, outputs_asked) = channel();
    let (ready, wait_ready) = channel();
    let (views, mark) = (Arc::new(ArcSwap::from_pointee(MultiviewView::default())), Arc::new(AtomicU64::new(0)));
    let (thread_views, thread_mark) = (views.clone(), mark.clone());
    let run = move || match MultiviewThread::new(group, settings, outputs_asked, thread_views, thread_mark) {
        Ok(thread) => {
            let _ = ready.send(Ok(()));
            thread.run(received);
        }
        Err(e) => {
            let _ = ready.send(Err(e));
        }
    };
    let thread = std::thread::Builder::new().name("multiview".into()).spawn(run).map_err(|e| e.to_string())?;
    wait_ready.recv().map_err(|_| "the multiview's thread ended".to_string())??;
    Ok(MultiviewHandle { views, mark, commands, outputs, thread: Some(thread) })
}
