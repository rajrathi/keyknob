//! Which app is in front, and which apps are running (NSWorkspace).

use crate::status::RunningApp;
use objc2::rc::autoreleasepool;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use std::ffi::{c_char, CStr};

/// NSApplicationActivationPolicyRegular: apps with a Dock icon.
const POLICY_REGULAR: isize = 0;

unsafe fn ns_string(s: *mut AnyObject) -> Option<String> {
    if s.is_null() {
        return None;
    }
    let p: *const c_char = msg_send![s, UTF8String];
    (!p.is_null()).then(|| CStr::from_ptr(p).to_string_lossy().into_owned())
}

unsafe fn workspace() -> *mut AnyObject {
    msg_send![class!(NSWorkspace), sharedWorkspace]
}

/// Bundle id of the frontmost app, e.g. `com.apple.Safari`.
pub fn frontmost_bundle_id() -> Option<String> {
    autoreleasepool(|_| unsafe {
        let app: *mut AnyObject = msg_send![workspace(), frontmostApplication];
        if app.is_null() {
            return None;
        }
        ns_string(msg_send![app, bundleIdentifier])
    })
}

/// Running apps with a Dock icon, by name, one entry per bundle id.
pub fn running_apps() -> Vec<RunningApp> {
    let mut out: Vec<RunningApp> = autoreleasepool(|_| unsafe {
        let list: *mut AnyObject = msg_send![workspace(), runningApplications];
        if list.is_null() {
            return vec![];
        }
        let n: usize = msg_send![list, count];
        let mut v = Vec::new();
        for i in 0..n {
            let app: *mut AnyObject = msg_send![list, objectAtIndex: i];
            if app.is_null() {
                continue;
            }
            let policy: isize = msg_send![app, activationPolicy];
            if policy != POLICY_REGULAR {
                continue;
            }
            let Some(bundle_id) = ns_string(msg_send![app, bundleIdentifier]) else { continue };
            let name = ns_string(msg_send![app, localizedName]).unwrap_or_else(|| bundle_id.clone());
            v.push(RunningApp { bundle_id, name });
        }
        v
    });
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out.dedup_by(|a, b| a.bundle_id == b.bundle_id);
    out
}
