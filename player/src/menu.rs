//! The Mac's menu bar: "Open UI" at the top of the program's own menu, over what winit puts there (About, Hide, Quit).

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{class, define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};

use crate::wiring::controllers::WebUiAddress;

define_class!(
    /// What the menu's item calls.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "LaternaOpenUi"]
    #[ivars = WebUiAddress]
    struct OpenUi;

    impl OpenUi {
        #[unsafe(method(openUi:))]
        fn open_ui(&self, _sender: Option<&AnyObject>) {
            self.ivars().open("/");
        }
    }
);

/// Puts "Open UI" (Cmd-O) into the menu; for the running event loop's thread, once.
pub fn add_open_ui(address: WebUiAddress) {
    let Some(main) = MainThreadMarker::new() else { return };
    let target = OpenUi::alloc(main).set_ivars(address);
    // Safety: AppKit on the main thread, with the types its headers give; the objects are retained while they are used.
    unsafe {
        let target: Retained<OpenUi> = msg_send![super(target), init];
        let Some(menu) = program_menu() else { return };
        let item: Retained<AnyObject> = msg_send![msg_send![class!(NSMenuItem), alloc], initWithTitle: &*string("Open UI"), action: sel!(openUi:), keyEquivalent: &*string("o")];
        let _: () = msg_send![&*item, setTarget: &*target];
        let separator: Retained<AnyObject> = msg_send![class!(NSMenuItem), separatorItem];
        let _: () = msg_send![&*menu, insertItem: &*item, atIndex: 0isize];
        let _: () = msg_send![&*menu, insertItem: &*separator, atIndex: 1isize];
        // (an item does not keep its target: this one is there as long as the program)
        std::mem::forget(target);
    }
}

/// The first menu of the bar; None: there is no menu bar.
unsafe fn program_menu() -> Option<Retained<AnyObject>> {
    let app: Retained<AnyObject> = msg_send![class!(NSApplication), sharedApplication];
    let bar: Option<Retained<AnyObject>> = msg_send![&*app, mainMenu];
    let bar = bar?;
    let items: isize = msg_send![&*bar, numberOfItems];
    if items == 0 {
        return None;
    }
    let first: Retained<AnyObject> = msg_send![&*bar, itemAtIndex: 0isize];
    msg_send![&*first, submenu]
}

/// An NSString (`text` without NUL).
unsafe fn string(text: &str) -> Retained<AnyObject> {
    let text = std::ffi::CString::new(text).unwrap_or_default();
    msg_send![class!(NSString), stringWithUTF8String: text.as_ptr()]
}
