use std::cell::Cell;
use std::ffi::{c_short, c_void};

use cef::application_mac::{CefAppProtocol, CrAppControlProtocol, CrAppProtocol};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyObject, Bool, NSObjectProtocol};
use objc2::{ClassType, DefinedClass, MainThreadMarker, define_class, extern_methods, msg_send};
use objc2_app_kit::{NSApp, NSApplication, NSEvent, NSEventModifierFlags, NSEventType};
use objc2_foundation::{NSInteger, NSPoint, NSProcessInfo};

thread_local! {
    static SYNTHESIZE_CURRENT_EVENT_DEPTH: Cell<u32> = const { Cell::new(0) };
}

#[derive(Default)]
pub struct AppIvars {
    handling_send_event: Cell<Bool>,
}

define_class!(
    #[unsafe(super(NSApplication))]
    #[name = "KradCefApplication"]
    #[ivars = AppIvars]
    pub struct KradCefApplication;

    impl KradCefApplication {
        #[unsafe(method(sendEvent:))]
        unsafe fn send_event(&self, event: &NSEvent) {
            let prev = self.ivars().handling_send_event.get();
            self.ivars().handling_send_event.set(Bool::YES);
            // SAFETY: the superclass handles the same live event with the same signature.
            let _: () = unsafe { msg_send![super(self), sendEvent: event] };
            self.ivars().handling_send_event.set(prev);
        }

        #[unsafe(method(currentEvent))]
        unsafe fn current_event(&self) -> *mut NSEvent {
            if self.ivars().handling_send_event.get() == Bool::NO
                && SYNTHESIZE_CURRENT_EVENT_DEPTH.with(|depth| depth.get() > 0)
            {
                synthetic_current_event()
            } else {
                // SAFETY: Delegates directly to `NSApplication::currentEvent` while a real AppKit
                // `sendEvent:` is in flight or outside a `with_synthetic_current_event` scope; the
                // returned pointer is non-owning and may be null.
                unsafe { msg_send![super(self), currentEvent] }
            }
        }
    }

    unsafe impl CrAppControlProtocol for KradCefApplication {
        #[unsafe(method(setHandlingSendEvent:))]
        unsafe fn set_handling_send_event(&self, handling: Bool) {
            self.ivars().handling_send_event.set(handling);
        }
    }

    unsafe impl CrAppProtocol for KradCefApplication {
        #[unsafe(method(isHandlingSendEvent))]
        unsafe fn is_handling_send_event(&self) -> Bool {
            self.ivars().handling_send_event.get()
        }
    }

    unsafe impl CefAppProtocol for KradCefApplication {}
);

impl KradCefApplication {
    extern_methods! {
        #[unsafe(method(sharedApplication))]
        pub fn shared_application() -> Retained<Self>;
    }
}

fn mach_uptime_seconds() -> f64 {
    NSProcessInfo::processInfo().systemUptime()
}

struct DepthGuard(u32);
impl Drop for DepthGuard {
    fn drop(&mut self) {
        SYNTHESIZE_CURRENT_EVENT_DEPTH.with(|depth| depth.set(self.0));
    }
}

pub(crate) fn with_synthetic_current_event<R>(f: impl FnOnce() -> R) -> R {
    if MainThreadMarker::new().is_none() {
        return f();
    }
    autoreleasepool(|_| {
        let prev = SYNTHESIZE_CURRENT_EVENT_DEPTH.with(|depth| {
            let current = depth.get();
            depth.set(current.saturating_add(1));
            current
        });
        let _guard = DepthGuard(prev);
        f()
    })
}

fn synthetic_current_event() -> *mut NSEvent {
    let timestamp = mach_uptime_seconds();
    // SAFETY: `+[NSEvent otherEventWithType:...]` runs on the main thread after
    // `ensure_ns_application()`; `context` is unused and accepts `nil` per AppKit headers, all
    // nine argument types match AppKit's Objective-C signature, and the returned pointer is
    // nullable and autoreleased (+0) in the enclosing autorelease pool.
    unsafe {
        msg_send![
            NSEvent::class(),
            otherEventWithType: NSEventType::ApplicationDefined,
            location: NSPoint::ZERO,
            modifierFlags: NSEventModifierFlags::empty(),
            timestamp: timestamp,
            windowNumber: 0 as NSInteger,
            context: std::ptr::null_mut::<AnyObject>(),
            subtype: 0 as c_short,
            data1: 0 as NSInteger,
            data2: 0 as NSInteger,
        ]
    }
}

pub fn ensure_ns_application() -> bool {
    let Some(main_thread) = MainThreadMarker::new() else {
        return false;
    };
    KradCefApplication::shared_application();
    NSApp(main_thread).isKindOfClass(KradCefApplication::class())
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFRunLoopDefaultMode: *const c_void;
    fn CFRunLoopRunInMode(
        mode: *const c_void,
        seconds: f64,
        return_after_source_handled: u8,
    ) -> i32;
}

const RUN_LOOP_TIMED_OUT: i32 = 3;
const RUN_LOOP_HANDLED_SOURCE: i32 = 4;

pub(crate) fn drain_run_loop(max_drain: usize) {
    let mut checked_timer_chain = false;
    for _ in 0..max_drain {
        // SAFETY: `kCFRunLoopDefaultMode` is a valid CoreFoundation mode constant and this runs
        // on the main thread after `ensure_ns_application()`.
        let result = unsafe { CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.0, 1) };
        if result == RUN_LOOP_HANDLED_SOURCE {
            checked_timer_chain = false;
        } else if result == RUN_LOOP_TIMED_OUT && !checked_timer_chain {
            checked_timer_chain = true;
        } else {
            return;
        }
    }
}
