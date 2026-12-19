//! macOS: no display or system sleep and no App Nap while a show runs.

/// Until the process ends: no display or system sleep, and no App Nap (macOS slows down an app whose windows are
/// covered).
pub fn stay_awake() {
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    const USER_INITIATED: u64 = 0x00FF_FFFF; // includes "no idle system sleep"
    const LATENCY_CRITICAL: u64 = 0xFF_0000_0000;
    const NO_DISPLAY_SLEEP: u64 = 1 << 40;
    unsafe {
        let why: *mut AnyObject = msg_send![class!(NSString), stringWithUTF8String: c"live show output".as_ptr()];
        let info: *mut AnyObject = msg_send![class!(NSProcessInfo), processInfo];
        let activity: *mut AnyObject = msg_send![info, beginActivityWithOptions: USER_INITIATED | LATENCY_CRITICAL | NO_DISPLAY_SLEEP, reason: why];
        // the activity lasts as long as this object: for good
        let _: *mut AnyObject = msg_send![activity, retain];
    }
}
