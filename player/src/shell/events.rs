//! winit's events: the show started on resume, the windows' events handed to it, the multiview redrawn at its own
//! rate.

use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::window::WindowId;

use super::live::Live;
use super::Shell;

impl ApplicationHandler for Shell {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        self.start(|start, options| Live::start_windowed(start, options, el));
        if self.quit_requested() {
            el.exit();
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        self.window_event(id, event);
        if self.quit_requested() {
            el.exit();
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let next_frame = self.live().and_then(|live| live.between_frames(el));
        if crate::stop::asked() {
            el.exit();
        }
        if let Some(t) = next_frame {
            el.set_control_flow(ControlFlow::WaitUntil(t));
        }
    }

    /// (after Cmd+Q the process ends without coming back from the event loop: the outputs are closed here)
    fn exiting(&mut self, _el: &ActiveEventLoop) {
        self.close();
    }
}
