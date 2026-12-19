//! The windows' events while the show runs: keys, close buttons, a new scale, the multiview's redraw.

use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::window::WindowId;

use super::Live;
use crate::shell::quit::Quit;

impl Live {
    /// An event of window `id`. The multiview's redraw is the main thread's frame.
    pub(in crate::shell) fn window_event(&mut self, id: WindowId, event: WindowEvent, quit: &mut Quit) {
        let output_window = self.output_windows.as_ref().and_then(|w| w.me_of(id));
        match event {
            // closing an output window hides it; closing the multiview is a quit request like Q
            WindowEvent::CloseRequested => match (output_window, &mut self.output_windows) {
                (Some(me), Some(w)) => w.close_requested(me),
                _ => self.keyboard.quit(),
            },
            WindowEvent::ScaleFactorChanged { .. } => {
                if let (Some(me), Some(w)) = (output_window, &self.output_windows) {
                    w.rescaled(me);
                }
            }
            WindowEvent::ModifiersChanged(m) => self.keyboard.set_ctrl(m.state().control_key() || m.state().super_key()),
            WindowEvent::KeyboardInput { event: KeyEvent { logical_key, state: ElementState::Pressed, .. }, .. } => self.keyboard.key(&logical_key, output_window),
            WindowEvent::RedrawRequested if self.multiview.is(id) => self.frame(quit),
            _ => {}
        }
    }
}
