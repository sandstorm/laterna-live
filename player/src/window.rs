//! Window helpers of the window shell (shell/): the event loop, the native handles ANGLE draws into, plain output windows.
//! macOS: ANGLE (Metal) draws into the view's CALayer. Linux: X11 (Wayland sessions run it through XWayland).

use std::ffi::c_void;

use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::Window;

use laterna_base_gl::NativeDisplay;

#[cfg(target_os = "linux")]
pub(crate) fn event_loop() -> Result<EventLoop<()>, String> {
    use winit::platform::x11::EventLoopBuilderExtX11;
    EventLoop::builder().with_x11().build().map_err(|e| e.to_string())
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn event_loop() -> Result<EventLoop<()>, String> {
    EventLoop::new().map_err(|e| e.to_string())
}

pub(crate) fn native_display(el: &ActiveEventLoop) -> Result<Option<NativeDisplay>, String> {
    let handle = el.display_handle().map_err(|e| e.to_string())?;
    Ok(match handle.as_raw() {
        RawDisplayHandle::Xlib(d) => Some(NativeDisplay {
            platform: laterna_base_gl::EGL_PLATFORM_X11_KHR,
            display: d.display.map_or(std::ptr::null_mut(), |p| p.as_ptr()),
        }),
        _ => None,
    })
}

/// Output windows show their picture as it is, without what is behind them: macOS then need not mix them with other
/// windows. Called again when the window moved to a display with another scale (its pixels follow).
pub(crate) fn plain_output(window: &Window) {
    #[cfg(target_os = "macos")]
    {
        use objc2::runtime::AnyObject;
        use objc2::{class, msg_send};
        let Ok(handle) = window.window_handle() else { return };
        let RawWindowHandle::AppKit(h) = handle.as_raw() else { return };
        unsafe {
            let host = metal_host_layer(h.ns_view.as_ptr(), window.scale_factor()) as *mut AnyObject;
            let _: () = msg_send![&*host, setOpaque: true];
            // the CAMetalLayer ANGLE made
            let layers: *mut AnyObject = msg_send![&*host, sublayers];
            if !layers.is_null() {
                let n: usize = msg_send![layers, count];
                for i in 0..n {
                    let l: *mut AnyObject = msg_send![layers, objectAtIndex: i];
                    let _: () = msg_send![l, setOpaque: true];
                }
            }
            let view = &*(h.ns_view.as_ptr() as *const AnyObject);
            let win: *mut AnyObject = msg_send![view, window];
            if !win.is_null() {
                let black: *mut AnyObject = msg_send![class!(NSColor), blackColor];
                let _: () = msg_send![win, setOpaque: true];
                let _: () = msg_send![win, setBackgroundColor: black];
            }
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = window;
}

pub(crate) fn native_window(window: &Window) -> Result<*mut c_void, String> {
    let handle = window.window_handle().map_err(|e| e.to_string())?;
    match handle.as_raw() {
        #[cfg(target_os = "macos")]
        RawWindowHandle::AppKit(h) => Ok(metal_host_layer(h.ns_view.as_ptr(), window.scale_factor())),
        RawWindowHandle::Xlib(h) => Ok(h.window as usize as *mut c_void),
        other => Err(format!("unsupported window system: {:?}", other)),
    }
}

/// ANGLE's Metal backend renders into a CAMetalLayer it attaches to the CALayer it is given.
#[cfg(target_os = "macos")]
fn metal_host_layer(ns_view: *mut c_void, scale: f64) -> *mut c_void {
    use objc2::msg_send;
    use objc2::runtime::AnyObject;
    unsafe {
        let view = &*(ns_view as *const AnyObject);
        let _: () = msg_send![view, setWantsLayer: true];
        let layer: *mut AnyObject = msg_send![view, layer];
        let _: () = msg_send![&*layer, setContentsScale: scale];
        layer as *mut c_void
    }
}
