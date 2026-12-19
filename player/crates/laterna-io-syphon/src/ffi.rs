//! The C ABI of native/syphon_shim.m and the IOSurface calls, with thin safe wrappers. Nothing else in the crate
//! calls `cn_syphon_*` or `IOSurface*`.

use std::ffi::{c_char, c_int, c_void, CStr, CString};

extern "C" {
    fn cn_syphon_server_new(name: *const c_char) -> *mut c_void;
    fn cn_syphon_server_surface(server: *mut c_void, width: usize, height: usize) -> *mut c_void;
    fn cn_syphon_server_publish(server: *mut c_void);
    fn cn_syphon_server_has_clients(server: *mut c_void) -> c_int;
    fn cn_syphon_server_free(server: *mut c_void);
    fn cn_syphon_pump(seconds: f64);
    fn cn_syphon_list() -> *mut c_char;
    fn cn_free(p: *mut c_void);
    fn cn_syphon_client_new(name: *const c_char) -> *mut c_void;
    fn cn_syphon_client_has_new_frame(client: *mut c_void) -> c_int;
    fn cn_syphon_client_surface(client: *mut c_void) -> *mut c_void;
    fn cn_syphon_client_free(client: *mut c_void);
    fn CFRelease(p: *const c_void);
    fn IOSurfaceLock(s: *mut c_void, options: u32, seed: *mut u32) -> c_int;
    fn IOSurfaceUnlock(s: *mut c_void, options: u32, seed: *mut u32) -> c_int;
    fn IOSurfaceGetBaseAddress(s: *mut c_void) -> *mut c_void;
    fn IOSurfaceGetBytesPerRow(s: *mut c_void) -> usize;
    fn IOSurfaceGetWidth(s: *mut c_void) -> usize;
    fn IOSurfaceGetHeight(s: *mut c_void) -> usize;
}

/// An IOSurfaceRef we hold one reference to; `release` gives it up (not on drop: a surface bound to GL must
/// outlive the binding).
pub(crate) struct IoSurface(*mut c_void);

impl IoSurface {
    pub(crate) fn as_ptr(&self) -> *mut c_void {
        self.0
    }

    pub(crate) fn width(&self) -> usize {
        unsafe { IOSurfaceGetWidth(self.0) }
    }

    pub(crate) fn height(&self) -> usize {
        unsafe { IOSurfaceGetHeight(self.0) }
    }

    /// Calls `read(rows, bytes_per_row)` with the surface locked read-only.
    pub(crate) fn read_locked<T>(&self, read: impl FnOnce(&[u8], usize) -> T) -> T {
        const READ_ONLY: u32 = 1;
        unsafe {
            let stride = IOSurfaceGetBytesPerRow(self.0);
            IOSurfaceLock(self.0, READ_ONLY, std::ptr::null_mut());
            let base = IOSurfaceGetBaseAddress(self.0) as *const u8;
            let bytes = std::slice::from_raw_parts(base, stride * self.height());
            let result = read(bytes, stride);
            IOSurfaceUnlock(self.0, READ_ONLY, std::ptr::null_mut());
            result
        }
    }

    pub(crate) fn release(self) {
        unsafe { CFRelease(self.0) }
    }
}

/// A Syphon server announced on this machine.
pub(crate) struct Server(*mut c_void);

impl Server {
    pub(crate) fn new(name: &str) -> Option<Server> {
        let name = CString::new(name).ok()?;
        let server = unsafe { cn_syphon_server_new(name.as_ptr()) };
        (!server.is_null()).then_some(Server(server))
    }

    /// A new BGRA8 IOSurface of this size that `publish` hands out.
    pub(crate) fn surface(&self, width: usize, height: usize) -> Option<IoSurface> {
        let surface = unsafe { cn_syphon_server_surface(self.0, width, height) };
        (!surface.is_null()).then_some(IoSurface(surface))
    }

    /// Tells the clients that the surface holds a new frame.
    pub(crate) fn publish(&self) {
        unsafe { cn_syphon_server_publish(self.0) }
    }

    pub(crate) fn has_clients(&self) -> bool {
        unsafe { cn_syphon_server_has_clients(self.0) != 0 }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        unsafe { cn_syphon_server_free(self.0) }
    }
}

/// A connection to a server.
pub(crate) struct Client(*mut c_void);

impl Client {
    pub(crate) fn connect(name: &str) -> Option<Client> {
        let name = CString::new(name).ok()?;
        let client = unsafe { cn_syphon_client_new(name.as_ptr()) };
        (!client.is_null()).then_some(Client(client))
    }

    pub(crate) fn has_new_frame(&self) -> bool {
        unsafe { cn_syphon_client_has_new_frame(self.0) != 0 }
    }

    /// The server's current frame.
    pub(crate) fn surface(&self) -> Option<IoSurface> {
        let surface = unsafe { cn_syphon_client_surface(self.0) };
        (!surface.is_null()).then_some(IoSurface(surface))
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        unsafe { cn_syphon_client_free(self.0) }
    }
}

/// Runs the run loop for `seconds` (0 = what is pending).
pub(crate) fn pump(seconds: f64) {
    unsafe { cn_syphon_pump(seconds) }
}

/// The servers as lines "app\tserver\tuuid".
pub(crate) fn list() -> String {
    unsafe {
        let text = cn_syphon_list();
        let lines = CStr::from_ptr(text).to_string_lossy().into_owned();
        cn_free(text as *mut c_void);
        lines
    }
}
