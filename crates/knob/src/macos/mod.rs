//! macOS backend: one HID-level event tap sees the volume keys (system-defined
//! events) and F15 (the knob press). `MacHub` decides; dropped events become
//! actions, run by a worker thread through `MacOutput` so the tap callback
//! returns at once (macOS disables slow taps).
//!
//! Needs Accessibility permission (an event tap that can drop events).

mod ffi;
mod output;
pub use output::MacOutput;

use crate::mackeys::{decode_aux, EVENT_SYSTEM_DEFINED, OWN_EVENT_TAG, SUBTYPE_AUX_CONTROL};
use crate::machub::{MacEvent, MacHub, Verdict};
use crate::rules::KnobConfig;
use crate::runner::{ChannelOutput, Output};
use crate::status::{BackendHandle, BackendStatus};
use ffi::*;
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use std::ffi::c_void;
use std::sync::{mpsc, Arc, Mutex, RwLock};
use std::time::Duration;

const ATTACHED: &str = "Volume keys and F15 from any keyboard (macOS can't tell keyboards apart)";
const NEEDS_ACCESSIBILITY: &str = "Keyknob needs Accessibility permission to handle the knob. Click “Allow…”, turn Keyknob on in the list (and under Input Monitoring if macOS asks), and the knob starts working within a few seconds.";

struct Tap {
    hub: Mutex<MacHub<ChannelOutput>>,
    config: Arc<RwLock<KnobConfig>>,
    current: Mutex<KnobConfig>,
    port: Mutex<CFMachPortRef>,
}

// The port is only used to re-enable the tap from its own callback.
unsafe impl Send for Tap {}
unsafe impl Sync for Tap {}

/// Is Keyknob allowed to use an event tap? With `prompt`, macOS shows its
/// "allow in Accessibility settings" dialog (once per launch at most).
pub fn accessibility_trusted(prompt: bool) -> bool {
    unsafe {
        if !prompt {
            return AXIsProcessTrusted();
        }
        let keys = [kAXTrustedCheckOptionPrompt];
        let values = [kCFBooleanTrue];
        let dict = CFDictionaryCreate(
            std::ptr::null(),
            keys.as_ptr(),
            values.as_ptr(),
            1,
            &kCFTypeDictionaryKeyCallBacks as *const c_void,
            &kCFTypeDictionaryValueCallBacks as *const c_void,
        );
        let ok = AXIsProcessTrustedWithOptions(dict);
        if !dict.is_null() {
            CFRelease(dict);
        }
        ok
    }
}

/// Asks macOS for both permissions Keyknob uses: Accessibility (the knob's
/// event tap) and Input Monitoring (key events; also reading the keyboard's
/// settings interface). macOS shows its own dialogs.
pub fn request_permissions() {
    accessibility_trusted(true);
    unsafe {
        if !CGPreflightListenEventAccess() {
            CGRequestListenEventAccess();
        }
    }
}

/// `subtype` and `data1` of a system-defined event, via NSEvent.
fn system_defined(event: CGEventRef) -> Option<(i16, i64)> {
    autoreleasepool(|_| unsafe {
        let ns: Option<Retained<AnyObject>> = msg_send![class!(NSEvent), eventWithCGEvent: event];
        let ns = ns?;
        let subtype: i16 = msg_send![&*ns, subtype];
        let data1: isize = msg_send![&*ns, data1];
        Some((subtype, data1 as i64))
    })
}

#[allow(non_upper_case_globals)]
fn to_mac_event(etype: u32, event: CGEventRef) -> Option<MacEvent> {
    unsafe {
        match etype {
            kCGEventKeyDown | kCGEventKeyUp => Some(MacEvent::Key {
                keycode: CGEventGetIntegerValueField(event, kCGKeyboardEventKeycode) as u16,
                down: etype == kCGEventKeyDown,
                repeat: CGEventGetIntegerValueField(event, kCGKeyboardEventAutorepeat) != 0,
            }),
            EVENT_SYSTEM_DEFINED => {
                let (subtype, data1) = system_defined(event)?;
                if subtype != SUBTYPE_AUX_CONTROL {
                    return None;
                }
                let a = decode_aux(data1);
                Some(MacEvent::Aux { key: a.key, down: a.down, repeat: a.repeat })
            }
            _ => None,
        }
    }
}

extern "C" fn callback(_proxy: CGEventTapProxy, etype: u32, event: CGEventRef, user_info: *mut c_void) -> CGEventRef {
    let tap = unsafe { &*(user_info as *const Tap) };
    if etype == kCGEventTapDisabledByTimeout || etype == kCGEventTapDisabledByUserInput {
        if let Ok(p) = tap.port.lock() {
            unsafe { CGEventTapEnable(*p, true) };
        }
        return event;
    }
    if event.is_null() || unsafe { CGEventGetIntegerValueField(event, kCGEventSourceUserData) } == OWN_EVENT_TAG {
        return event;
    }
    // cheap exit for ordinary typing: only F15 matters among key events
    if etype != EVENT_SYSTEM_DEFINED
        && unsafe { CGEventGetIntegerValueField(event, kCGKeyboardEventKeycode) } as u16 != crate::mackeys::KVK_F15
    {
        return event;
    }
    let Some(ev) = to_mac_event(etype, event) else { return event };
    let Ok(mut hub) = tap.hub.lock() else { return event };
    if let (Ok(c), Ok(mut cur)) = (tap.config.try_read(), tap.current.lock()) {
        if *c != *cur {
            *cur = c.clone();
            hub.set_config(cur.clone());
        }
    }
    let flags = unsafe { CGEventSourceFlagsState(kCGEventSourceStateHIDSystemState) };
    match hub.handle(ev, flags, std::time::Instant::now()) {
        Verdict::Pass => event,
        Verdict::Drop => std::ptr::null_mut(),
    }
}

fn set_status(st: &Mutex<BackendStatus>, attached: bool, error: Option<String>, needs: Option<&str>) {
    if let Ok(mut s) = st.lock() {
        s.attached = if attached { vec![ATTACHED.to_string()] } else { vec![] };
        s.error = error;
        s.needs_permission = needs.map(String::from);
    }
}

pub fn spawn(config: Arc<RwLock<KnobConfig>>) -> BackendHandle {
    let status = Arc::new(Mutex::new(BackendStatus::default()));
    let st = status.clone();
    std::thread::Builder::new().name("keyknob-knob".into()).spawn(move || run(config, st)).expect("spawn knob thread");
    BackendHandle { status }
}

fn run(config: Arc<RwLock<KnobConfig>>, st: Arc<Mutex<BackendStatus>>) {
    // Wait (without nagging) until the user has allowed Keyknob.
    while !accessibility_trusted(false) {
        set_status(&st, false, Some(NEEDS_ACCESSIBILITY.into()), Some("accessibility"));
        std::thread::sleep(Duration::from_secs(2));
    }

    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("keyknob-actions".into())
        .spawn(move || {
            let mut out = MacOutput::new();
            for job in rx {
                match job {
                    crate::runner::Job::Run(a, ev) => out.run(&a, ev),
                    crate::runner::Job::Switch(o) => out.switch(o),
                }
            }
        })
        .expect("spawn actions thread");

    let current = config.read().map(|c| c.clone()).unwrap_or_default();
    let tap: &'static Tap = Box::leak(Box::new(Tap {
        hub: Mutex::new(MacHub::new(current.clone(), ChannelOutput(tx), Arc::new(Mutex::new(crate::switcher::Switcher::new())))),
        config,
        current: Mutex::new(current),
        port: Mutex::new(std::ptr::null_mut()),
    }));
    let mask: u64 = (1 << kCGEventKeyDown) | (1 << kCGEventKeyUp) | (1 << EVENT_SYSTEM_DEFINED);
    loop {
        let port = unsafe {
            CGEventTapCreate(
                kCGHIDEventTap,
                kCGHeadInsertEventTap,
                kCGEventTapOptionDefault,
                mask,
                callback,
                tap as *const Tap as *mut c_void,
            )
        };
        if port.is_null() {
            set_status(&st, false, Some(NEEDS_ACCESSIBILITY.into()), Some("accessibility"));
            std::thread::sleep(Duration::from_secs(2));
            continue;
        }
        if let Ok(mut p) = tap.port.lock() {
            *p = port;
        }
        set_status(&st, true, None, None);
        unsafe {
            let source = CFMachPortCreateRunLoopSource(std::ptr::null(), port, 0);
            CFRunLoopAddSource(CFRunLoopGetCurrent(), source, kCFRunLoopCommonModes);
            CGEventTapEnable(port, true);
            CFRunLoopRun(); // runs for the life of the app
        }
        set_status(&st, false, Some("The knob helper stopped unexpectedly; restarting it.".into()), None);
        std::thread::sleep(Duration::from_secs(2));
    }
}
