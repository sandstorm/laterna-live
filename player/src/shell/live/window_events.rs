//! The windows' events while the show runs: keys, close buttons, a new scale.

use laterna_core::api::command::InternalCommand;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::window::WindowId;

use super::Live;

impl Live {
    /// An event of window `id`.
    pub(in crate::shell) fn window_event(&mut self, id: WindowId, event: WindowEvent) {
        let Some(windows) = &self.output_windows else { return };
        let window = windows.id_of(id);
        match event {
            // its output is switched off, and with that the window closes
            WindowEvent::CloseRequested => {
                if let Some(window) = window {
                    self.switcher.handle().send(InternalCommand::WindowClosed(window));
                }
            }
            WindowEvent::ScaleFactorChanged { .. } => windows.rescaled(id),
            WindowEvent::ModifiersChanged(m) => self.keyboard.set_ctrl(m.state().control_key() || m.state().super_key()),
            WindowEvent::KeyboardInput { event: KeyEvent { logical_key, state: ElementState::Pressed, .. }, .. } => self.keyboard.key(&logical_key, window),
            _ => {}
        }
    }
}
