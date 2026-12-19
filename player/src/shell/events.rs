//! winit's events: windows opened on resume, keys and close requests, the multiview redrawn at its own rate.

use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::window::WindowId;

use super::keys::{window_key, KeyAction};
use super::multiview::MULTIVIEW_FPS;
use super::state::WindowChange;
use super::Shell;

impl ApplicationHandler for Shell {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.running.is_some() {
            return;
        }
        if let Err(e) = self.open_windows(el) {
            self.quitting.error = Some(e);
            el.exit();
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(r) = self.running.as_ref() else { return };
        let mv_id = r.mv_window.as_ref().map(|w| w.1.id());
        let out_me = r.mes.iter().position(|b| b.out.as_ref().is_some_and(|o| o.window.id() == id));
        match event {
            // closing an output window hides it; closing the multiview is a quit request like Q
            WindowEvent::CloseRequested if out_me.is_some() => self.output_windows.changes.push(WindowChange::hide(out_me.unwrap())),
            WindowEvent::CloseRequested => self.keys.pending.push(KeyAction::Quit),
            WindowEvent::ScaleFactorChanged { .. } => {
                if let Some(o) = out_me.and_then(|i| r.mes[i].out.as_ref()) {
                    crate::window::plain_output(&o.window);
                }
            }
            WindowEvent::ModifiersChanged(m) => self.keys.ctrl = m.state().control_key() || m.state().super_key(),
            WindowEvent::KeyboardInput { event: KeyEvent { logical_key, state: ElementState::Pressed, .. }, .. } => {
                if let Some(a) = window_key(&logical_key, self.keys.ctrl) {
                    // O / F in an output window act on that window's ME
                    self.keys.pending.push(match a {
                        KeyAction::OutputWindow(None) => KeyAction::OutputWindow(out_me),
                        KeyAction::Fullscreen(None) => KeyAction::Fullscreen(out_me),
                        a => a,
                    });
                }
            }
            WindowEvent::RedrawRequested if Some(id) == mv_id => {
                self.step();
                if self.quitting.quit {
                    el.exit();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if self.running.is_some() {
            self.windows_requested(el);
        }
        if crate::stop::asked() {
            el.exit();
        }
        if let Some((_, w)) = self.running.as_ref().and_then(|r| r.mv_window.as_ref()) {
            let now = Instant::now();
            if now >= self.multiview.next_frame {
                w.request_redraw();
                let period = Duration::from_secs_f64(1.0 / MULTIVIEW_FPS);
                self.multiview.next_frame += period;
                if self.multiview.next_frame < now {
                    self.multiview.next_frame = now + period;
                }
            }
            el.set_control_flow(ControlFlow::WaitUntil(self.multiview.next_frame));
        }
    }

    /// (after Cmd+Q the process ends without coming back from the event loop: the outputs are closed here)
    fn exiting(&mut self, _el: &ActiveEventLoop) {
        self.close();
    }
}
