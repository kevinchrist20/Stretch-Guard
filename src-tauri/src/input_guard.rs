//! System-wide input guard for enforced breaks (macOS).
//!
//! While a break is active we install an active `CGEventTap` that
//! swallows keyboard, mouse and scroll events, so the user can't keep
//! working (or click the break away) during a break. Two deliberate
//! exceptions pass through:
//!
//! * `Escape` — the manual emergency exit, handled by the break window.
//! * Mouse *movement* — the cursor stays usable so the screen doesn't
//!   feel frozen; clicks are still swallowed.
//!
//! An active tap requires the macOS Accessibility (TCC) permission.
//! Without it, tap creation fails and we report `granted: false` so the
//! break overlay can tell the user how to fix it; the break still runs,
//! just unenforced. A watcher polls trust status and installs the tap
//! the moment permission is granted — even mid-break.

#[cfg(target_os = "macos")]
mod imp {
    use serde::Serialize;
    use std::ffi::c_void;
    use std::ptr;
    use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
    use std::thread;
    use std::time::Duration;
    use tauri::{AppHandle, Emitter};

    /// Whether the guard should currently be swallowing input.
    static ACTIVE: AtomicBool = AtomicBool::new(false);
    /// The installed tap handle (null until creation succeeds).
    static TAP: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
    /// Guards against spawning a second tap thread.
    static TAP_STARTED: AtomicBool = AtomicBool::new(false);
    /// Guards against spawning a second permission watcher.
    static WATCHER_STARTED: AtomicBool = AtomicBool::new(false);

    /// CGEventType values (see CGEventType.h).
    const LEFT_MOUSE_DOWN: u64 = 1;
    const LEFT_MOUSE_UP: u64 = 2;
    const RIGHT_MOUSE_DOWN: u64 = 3;
    const RIGHT_MOUSE_UP: u64 = 4;
    const MOUSE_MOVED: u32 = 5;
    const LEFT_MOUSE_DRAGGED: u64 = 6;
    const RIGHT_MOUSE_DRAGGED: u64 = 7;
    const KEY_DOWN: u32 = 10;
    const KEY_UP: u32 = 11;
    const FLAGS_CHANGED: u32 = 12;
    const SCROLL_WHEEL: u64 = 22;
    const OTHER_MOUSE_DOWN: u64 = 25;
    const OTHER_MOUSE_UP: u64 = 26;
    const OTHER_MOUSE_DRAGGED: u64 = 27;
    /// Special events the system delivers when a tap gets disabled.
    const TAP_DISABLED_BY_TIMEOUT: u32 = 0xFFFF_FFFE;
    const TAP_DISABLED_BY_USER_INPUT: u32 = 0xFFFF_FFFF;

    const SESSION_EVENT_TAP: u32 = 1; // kCGSessionEventTap
    const HEAD_INSERT_EVENT_TAP: u32 = 0; // kCGHeadInsertEventTap
    const EVENT_TAP_OPTION_DEFAULT: u32 = 0; // active filter
    /// kCGKeyboardEventKeycode — the field holding a key event's keycode.
    const KEYBOARD_EVENT_KEYCODE: u32 = 9;
    /// macOS virtual keycode for Escape.
    const ESCAPE_KEYCODE: i64 = 53;

    /// Everything the guard wants to see — blocked types plus the ones
    /// we pass through (mouse movement) so the callback can filter.
    const EVENT_MASK: u64 = (1 << LEFT_MOUSE_DOWN)
        | (1 << LEFT_MOUSE_UP)
        | (1 << RIGHT_MOUSE_DOWN)
        | (1 << RIGHT_MOUSE_UP)
        | (1 << MOUSE_MOVED as u64)
        | (1 << LEFT_MOUSE_DRAGGED)
        | (1 << RIGHT_MOUSE_DRAGGED)
        | (1 << KEY_DOWN as u64)
        | (1 << KEY_UP as u64)
        | (1 << FLAGS_CHANGED as u64)
        | (1 << SCROLL_WHEEL)
        | (1 << OTHER_MOUSE_DOWN)
        | (1 << OTHER_MOUSE_UP)
        | (1 << OTHER_MOUSE_DRAGGED);

    type CGEventTapProxy = *mut c_void;
    type CGEventRef = *mut c_void;
    type CGEventTapCallBackFn =
        Option<unsafe extern "C" fn(CGEventTapProxy, u32, CGEventRef, *mut c_void) -> CGEventRef>;

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventTapCreate(
            tap: u32,
            place: u32,
            options: u32,
            mask: u64,
            callback: CGEventTapCallBackFn,
            user_info: *mut c_void,
        ) -> *mut c_void;
        fn CGEventTapEnable(tap: *mut c_void, enable: bool);
        fn CGEventGetIntegerValueField(event: CGEventRef, field: u32) -> i64;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFMachPortCreateRunLoopSource(
            allocator: *const c_void,
            port: *mut c_void,
            order: isize,
        ) -> *mut c_void;
        fn CFRunLoopGetCurrent() -> *mut c_void;
        fn CFRunLoopAddSource(rl: *mut c_void, source: *mut c_void, mode: *const c_void);
        fn CFRunLoopRun();
        static kCFRunLoopCommonModes: *const c_void;
    }

    #[link(name = "ApplicationServices", kind = "framework")]
    extern "C" {
        fn AXIsProcessTrusted() -> bool;
    }

    #[derive(Debug, Clone, Serialize)]
    pub struct GuardStatus {
        pub granted: bool,
    }

    unsafe extern "C" fn tap_callback(
        _proxy: CGEventTapProxy,
        etype: u32,
        event: CGEventRef,
        _info: *mut c_void,
    ) -> CGEventRef {
        // The system disables taps on callback timeouts; re-arm and
        // continue guarding.
        if etype == TAP_DISABLED_BY_TIMEOUT || etype == TAP_DISABLED_BY_USER_INPUT {
            let tap = TAP.load(Ordering::SeqCst);
            if !tap.is_null() {
                CGEventTapEnable(tap, true);
            }
            return ptr::null_mut();
        }

        // Belt and suspenders: never block when the guard is off.
        if !ACTIVE.load(Ordering::SeqCst) {
            return event;
        }

        // Escape reaches the break window: the emergency exit.
        if etype == KEY_DOWN || etype == KEY_UP || etype == FLAGS_CHANGED {
            if CGEventGetIntegerValueField(event, KEYBOARD_EVENT_KEYCODE) == ESCAPE_KEYCODE {
                return event;
            }
            return ptr::null_mut();
        }

        // Cursor movement stays alive so the screen doesn't feel dead.
        if etype == MOUSE_MOVED {
            return event;
        }

        // Everything else — clicks, scroll, drags — is swallowed.
        //
        // Ownership: the event is retained (and later released) by the
        // calling code regardless of the return value — returning NULL
        // deletes it. Never CFRelease it here: the window server still
        // touches the event after this returns, and releasing it early
        // segfaults SkyLight (use-after-free, SIGSEGV).
        ptr::null_mut()
    }

    /// Creates the tap and pumps its run loop. Exits without installing
    /// anything if the Accessibility permission is missing; the
    /// permission watcher will retry once it is granted.
    unsafe fn run_tap_thread(app: AppHandle) {
        let tap = CGEventTapCreate(
            SESSION_EVENT_TAP,
            HEAD_INSERT_EVENT_TAP,
            EVENT_TAP_OPTION_DEFAULT,
            EVENT_MASK,
            Some(tap_callback),
            ptr::null_mut(),
        );
        if tap.is_null() {
            TAP_STARTED.store(false, Ordering::SeqCst);
            app.emit("input-guard-status", GuardStatus { granted: false })
                .ok();
            return;
        }

        TAP.store(tap, Ordering::SeqCst);
        let source = CFMachPortCreateRunLoopSource(ptr::null(), tap, 0);
        CFRunLoopAddSource(CFRunLoopGetCurrent(), source, kCFRunLoopCommonModes);
        app.emit("input-guard-status", GuardStatus { granted: true }).ok();
        // The tap lives for the app's lifetime; enable/disable is done
        // via CGEventTapEnable from other threads.
        CFRunLoopRun();
    }

    fn ensure_tap(app: &AppHandle) {
        let existing = TAP.load(Ordering::SeqCst);
        if !existing.is_null() {
            unsafe { CGEventTapEnable(existing, true) };
            return;
        }
        if !TAP_STARTED.swap(true, Ordering::SeqCst) {
            let app = app.clone();
            thread::spawn(move || unsafe { run_tap_thread(app) });
        }
    }

    /// While the tap is missing (no Accessibility permission yet), poll
    /// trust status and install the tap the instant it is granted.
    fn watch_permission(app: &AppHandle) {
        if !WATCHER_STARTED.swap(true, Ordering::SeqCst) {
            let app = app.clone();
            thread::spawn(move || loop {
                thread::sleep(Duration::from_secs(2));
                if !ACTIVE.load(Ordering::SeqCst) {
                    WATCHER_STARTED.store(false, Ordering::SeqCst);
                    break;
                }
                if unsafe { AXIsProcessTrusted() } {
                    WATCHER_STARTED.store(false, Ordering::SeqCst);
                    // Safe to spawn now — any previous tap thread exited
                    // without installing anything.
                    ensure_tap(&app);
                    break;
                }
            });
        }
    }

    pub fn enable(app: &AppHandle) {
        ACTIVE.store(true, Ordering::SeqCst);
        ensure_tap(app);
        if TAP.load(Ordering::SeqCst).is_null() {
            watch_permission(app);
        }
    }

    pub fn disable() {
        ACTIVE.store(false, Ordering::SeqCst);
        let tap = TAP.load(Ordering::SeqCst);
        if !tap.is_null() {
            unsafe { CGEventTapEnable(tap, false) };
        }
    }

    pub fn status() -> GuardStatus {
        GuardStatus {
            granted: !TAP.load(Ordering::SeqCst).is_null(),
        }
    }

    pub fn open_permission_settings() {
        std::process::Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
            .spawn()
            .ok();
    }
}

#[cfg(target_os = "macos")]
pub use imp::*;

/// Non-macOS builds: the guard is a no-op (breaks run unenforced).
#[cfg(not(target_os = "macos"))]
mod stub {
    use serde::Serialize;
    use tauri::AppHandle;

    #[derive(Debug, Clone, Serialize)]
    pub struct GuardStatus {
        pub granted: bool,
    }

    pub fn enable(_app: &AppHandle) {}
    pub fn disable() {}
    pub fn status() -> GuardStatus {
        GuardStatus { granted: false }
    }
    pub fn open_permission_settings() {}
}

#[cfg(not(target_os = "macos"))]
pub use stub::*;
