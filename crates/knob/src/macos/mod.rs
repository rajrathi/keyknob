//! macOS backend: one HID-level event tap sees the volume keys (system-defined
//! events) and F15 (the knob press). `MacHub` decides; dropped events become
//! actions, run by a worker thread through `MacOutput` so the tap callback
//! returns at once (macOS disables slow taps).
//!
//! Needs Accessibility permission (an event tap that can drop events).

pub mod apps;
mod ffi;
mod output;
pub use output::MacOutput;

use crate::mackeys::{decode_aux, EVENT_SYSTEM_DEFINED, OWN_EVENT_TAG, SUBTYPE_AUX_CONTROL};
use crate::machub::{MacEvent, MacHub, Verdict};
use crate::rules::KnobConfig;
use crate::runner::{ChannelOutput, Job, Output};
use crate::status::{BackendHandle, BackendStatus};
use crate::switcher::{SwitchOut, Switcher};
use ffi::*;
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use std::ffi::c_void;
use std::sync::{mpsc, Arc, Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant};

/// The app switcher, shared by the tap, the output thread and `release_keys`.
static SWITCHER: OnceLock<Arc<Mutex<Switcher>>> = OnceLock::new();

fn switcher() -> Arc<Mutex<Switcher>> {
    SWITCHER.get_or_init(|| Arc::new(Mutex::new(Switcher::new()))).clone()
}

/// Lets go of Keyknob's own ⌘ if the app switcher is open. Call before quitting.
pub fn release_keys() {
    let sw = switcher();
    let mut guard = sw.lock().unwrap_or_else(|e| e.into_inner());
    let mut out = MacOutput::new();
    for o in guard.close() {
        out.switch(o);
    }
    guard.cmd_up_posted(Instant::now());
}

const ATTACHED: &str = "Volume keys and F15 from any keyboard (macOS can't tell keyboards apart)";
const NEEDS_ACCESSIBILITY: &str = "Keyknob needs Accessibility permission to handle the knob. Click “Allow…”, turn Keyknob on in the list (and under Input Monitoring if macOS asks), and the knob starts working within a few seconds.";

struct Tap {
    hub: Mutex<MacHub<ChannelOutput>>,
    /// Frontmost app's bundle id, kept fresh by a small thread.
    app: Arc<Mutex<String>>,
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
            kCGEventFlagsChanged => Some(MacEvent::Flags { flags: CGEventGetFlags(event) }),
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
        && etype != kCGEventFlagsChanged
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
    if let Ok(app) = tap.app.try_lock() {
        hub.set_app(&app);
    }
    let flags = unsafe { CGEventSourceFlagsState(kCGEventSourceStateHIDSystemState) };
    match hub.handle(ev, flags, Instant::now()) {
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

    let (tx, rx) = mpsc::channel::<Job>();
    let sw = switcher();
    let (ticks, worker_sw) = (tx.clone(), sw.clone());
    std::thread::Builder::new()
        .name("keyknob-actions".into())
        .spawn(move || {
            let mut out = MacOutput::new();
            loop {
                match rx.recv_timeout(Duration::from_millis(100)) {
                    Ok(Job::Run(a, ev)) => out.run(&a, ev),
                    Ok(Job::Switch(o)) => {
                        out.switch(o);
                        if o == SwitchOut::CmdUp {
                            worker_sw.lock().unwrap_or_else(|e| e.into_inner()).cmd_up_posted(Instant::now());
                        }
                    }
                    // idle: let the switcher time out or notice a released
                    // modifier; its keys queue behind anything the tap already
                    // sent (sent under the same lock)
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        let flags = unsafe { CGEventSourceFlagsState(kCGEventSourceStateHIDSystemState) };
                        let [shift, ctrl, alt, win] = crate::mackeys::held(flags);
                        let guard = worker_sw.lock();
                        let mut guard = guard.unwrap_or_else(|e| e.into_inner());
                        for o in guard.tick(Instant::now(), crate::rules::Mods { shift, ctrl, alt, win }) {
                            let _ = ticks.send(Job::Switch(o));
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
        })
        .expect("spawn actions thread");

    let app = Arc::new(Mutex::new(String::new()));
    let tracked = app.clone();
    std::thread::Builder::new()
        .name("keyknob-frontmost".into())
        .spawn(move || loop {
            let now = apps::frontmost_bundle_id().unwrap_or_default();
            if let Ok(mut a) = tracked.lock() {
                if *a != now {
                    *a = now;
                }
            }
            std::thread::sleep(Duration::from_millis(250));
        })
        .expect("spawn frontmost thread");

    let current = config.read().map(|c| c.clone()).unwrap_or_default();
    let tap: &'static Tap = Box::leak(Box::new(Tap {
        hub: Mutex::new(MacHub::new(current.clone(), ChannelOutput(tx), sw)),
        app,
        config,
        current: Mutex::new(current),
        port: Mutex::new(std::ptr::null_mut()),
    }));
    let mask: u64 =
        (1 << kCGEventKeyDown) | (1 << kCGEventKeyUp) | (1 << kCGEventFlagsChanged) | (1 << EVENT_SYSTEM_DEFINED);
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
