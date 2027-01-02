//! Answers macOS when it asks the app to quit: Dock → Quit, logout, restart, shutdown.
//!
//! These arrive as `terminate:`, and AppKit then asks the application delegate
//! `applicationShouldTerminate:`. tao's delegate does not implement that method, so the
//! app would end at once and lose unsaved work. This adds the method to tao's delegate
//! class while the app starts; if tao ever implements it, that version is kept.
#![allow(unsafe_code)]
use crate::background::{self, Action, Runtime};
use objc2::{
    MainThreadMarker,
    ffi::class_addMethod,
    runtime::{AnyClass, AnyObject, Imp, Sel},
    sel,
};
use objc2_app_kit::NSApplication;
use objc2_foundation::NSAppleEventManager;
use std::sync::{OnceLock, atomic::Ordering};
use tauri::{AppHandle, Manager};

static APP: OnceLock<AppHandle> = OnceLock::new();

/// `NSApplicationTerminateReply`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(usize)]
enum Reply {
    Cancel = 0,
    Now = 1,
    Later = 2,
}

/// A quit from the Dock is cancelled and then follows the same route as Cmd+Q. When the
/// whole session ends, cancelling would stop the logout even with nothing to save, so
/// macOS waits for the answer instead. Dock → Quit must not wait like that: a direct
/// second `terminate:` during the wait ends the app without asking.
fn reply(exiting: bool, page_ready: bool, session_ends: bool) -> Reply {
    if exiting || (session_ends && !page_ready) {
        // Nothing can be open in a page that is not listening yet.
        Reply::Now
    } else if session_ends {
        Reply::Later
    } else {
        Reply::Cancel
    }
}

/// Logout, restart and shutdown give a reason with their quit event; the Dock does not.
fn session_ends() -> bool {
    /// `kAEQuitReason`, a four-character code.
    const QUIT_REASON: u32 = u32::from_be_bytes(*b"why?");
    let Some(event) = NSAppleEventManager::sharedAppleEventManager().currentAppleEvent() else {
        return false;
    };
    // SAFETY: the method takes an AEKeyword (u32) and returns an object or nil.
    let reason: Option<objc2::rc::Retained<AnyObject>> =
        unsafe { objc2::msg_send![&event, attributeDescriptorForKeyword: QUIT_REASON] };
    reason.is_some()
}

extern "C-unwind" fn should_terminate(_: &AnyObject, _: Sel, _: *mut AnyObject) -> usize {
    let Some(app) = APP.get() else {
        return Reply::Now as usize;
    };
    let state = app.state::<Runtime>();
    // AppKit is already waiting for one answer. Keep that request intact if
    // another termination arrives while the unsaved-work prompt is open.
    if state.system_waits.load(Ordering::SeqCst) {
        return Reply::Later as usize;
    }
    let answer = reply(
        state.exiting.load(Ordering::SeqCst),
        state.is_ready(),
        session_ends(),
    );
    if answer != Reply::Now {
        state
            .system_waits
            .store(answer == Reply::Later, Ordering::SeqCst);
        // Not on this thread: the request queue's lock may be held by a thread that
        // needs the main thread to continue.
        let app = app.clone();
        std::thread::spawn(move || background::request(&app, Action::Quit));
    }
    answer as usize
}

fn add_method(class: &AnyClass) -> bool {
    let method: extern "C-unwind" fn(&AnyObject, Sel, *mut AnyObject) -> usize = should_terminate;
    // SAFETY: the function matches the encoding: NSUInteger (Q), self (@), _cmd (:) and
    // the sender (@). `class_addMethod` never replaces a method the class already has.
    unsafe {
        let method = std::mem::transmute::<
            extern "C-unwind" fn(&AnyObject, Sel, *mut AnyObject) -> usize,
            Imp,
        >(method);
        class_addMethod(
            std::ptr::from_ref(class).cast_mut(),
            sel!(applicationShouldTerminate:),
            method,
            c"Q@:@".as_ptr(),
        )
        .as_bool()
    }
}

/// Call once on the main thread, after tao has set its delegate.
pub fn install(app: &AppHandle) {
    let delegate =
        MainThreadMarker::new().and_then(|main| NSApplication::sharedApplication(main).delegate());
    let _ = APP.set(app.clone());
    let added = delegate.is_some_and(|delegate| {
        let delegate: &AnyObject = delegate.as_ref();
        add_method(delegate.class())
    });
    if !added {
        eprintln!("Quitting from the Dock or by logging out will not ask about unsaved work.");
    }
}

/// Tells a waiting logout, restart or shutdown whether it may continue.
pub fn answer(app: &AppHandle, may_quit: bool) {
    let _ = app.run_on_main_thread(move || {
        if let Some(main) = MainThreadMarker::new() {
            NSApplication::sharedApplication(main).replyToApplicationShouldTerminate(may_quit);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2::{ClassType, runtime::ClassBuilder};
    use objc2_foundation::NSObject;

    #[test]
    fn dock_quit_is_cancelled_and_a_session_end_waits() {
        assert_eq!(reply(false, true, false), Reply::Cancel);
        assert_eq!(reply(false, true, true), Reply::Later);
    }
    #[test]
    fn nothing_holds_up_a_logout_before_the_page_listens_or_an_agreed_exit() {
        assert_eq!(reply(false, false, true), Reply::Now);
        assert_eq!(reply(true, true, true), Reply::Now);
        assert_eq!(reply(true, true, false), Reply::Now);
        // Like Cmd+Q: wait for the page, and exit on a second request.
        assert_eq!(reply(false, false, false), Reply::Cancel);
    }
    #[test]
    fn the_method_is_added_to_a_registered_class_only_once() {
        let class = ClassBuilder::new(c"ScribbleCapQuitTest", NSObject::class())
            .unwrap()
            .register();
        assert!(!class.responds_to(sel!(applicationShouldTerminate:)));
        assert!(add_method(class));
        assert!(class.responds_to(sel!(applicationShouldTerminate:)));
        assert!(!add_method(class), "an existing method must be kept");
    }
}
