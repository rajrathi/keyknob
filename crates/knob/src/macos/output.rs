//! Runs knob actions on macOS by posting events, tagged so Keyknob's own tap
//! lets them through.

use super::ffi::*;
use crate::action::{KnobAction, MediaKey};
use crate::mackeys::{
    aux_modifier_flags, combo, encode_aux, FLAG_COMMAND, FLAG_CONTROL, FLAG_FN, FLAG_NUMPAD, FLAG_SHIFT, KVK_COMMAND, KVK_LEFT, KVK_RIGHT, KVK_TAB, NX_BRIGHTNESS_DOWN, NX_BRIGHTNESS_UP, NX_MUTE, NX_NEXT, NX_PLAY,
    NX_PREVIOUS, NX_SOUND_DOWN, NX_SOUND_UP, OWN_EVENT_TAG, SUBTYPE_AUX_CONTROL,
};
use crate::rules::KnobEvent;
use crate::runner::Output;
use crate::switcher::SwitchOut;
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};

const KVK_EQUAL: u16 = 0x18;
const KVK_MINUS: u16 = 0x1b;

#[derive(Default)]
pub struct MacOutput;

/// Tags, posts and releases a CGEvent we created.
unsafe fn post(e: CGEventRef) {
    if e.is_null() {
        return;
    }
    CGEventSetIntegerValueField(e, kCGEventSourceUserData, OWN_EVENT_TAG);
    CGEventPost(kCGHIDEventTap, e);
    CFRelease(e as *const _);
}

impl MacOutput {
    pub fn new() -> Self {
        MacOutput
    }

    /// Presses and releases a media/volume/brightness key (the system shows its own HUD).
    fn aux(&mut self, key: u32, times: u32) {
        for _ in 0..times {
            for down in [true, false] {
                autoreleasepool(|_| unsafe {
                    let ev: Option<Retained<AnyObject>> = msg_send![
                        class!(NSEvent),
                        otherEventWithType: crate::mackeys::EVENT_SYSTEM_DEFINED as usize,
                        location: CGPoint::default(),
                        modifierFlags: aux_modifier_flags(down) as usize,
                        timestamp: 0.0f64,
                        windowNumber: 0isize,
                        context: std::ptr::null::<AnyObject>(),
                        subtype: SUBTYPE_AUX_CONTROL,
                        data1: encode_aux(key, down) as isize,
                        data2: -1isize
                    ];
                    if let Some(ev) = ev {
                        let cg: CGEventRef = msg_send![&*ev, CGEvent];
                        if !cg.is_null() {
                            // owned by the NSEvent: tag and post, don't release
                            CGEventSetIntegerValueField(cg, kCGEventSourceUserData, OWN_EVENT_TAG);
                            CGEventPost(kCGHIDEventTap, cg);
                        }
                    }
                });
            }
        }
    }

    fn key(&mut self, keycode: u16, down: bool, flags: u64) {
        unsafe {
            let e = CGEventCreateKeyboardEvent(std::ptr::null(), keycode, down);
            if !e.is_null() {
                CGEventSetFlags(e, flags);
            }
            post(e);
        }
    }

    /// A modifier key change, sent the way a real modifier is (flags-changed).
    fn modifier(&mut self, keycode: u16, down: bool, flags: u64) {
        unsafe {
            let e = CGEventCreateKeyboardEvent(std::ptr::null(), keycode, down);
            if !e.is_null() {
                CGEventSetType(e, kCGEventFlagsChanged);
                CGEventSetFlags(e, flags);
            }
            post(e);
        }
    }

    fn chord(&mut self, mod_keys: &[u16], key: Option<u16>, flags: u64) {
        for &m in mod_keys {
            self.key(m, true, flags);
        }
        if let Some(k) = key {
            self.key(k, true, flags);
            self.key(k, false, flags);
        }
        for &m in mod_keys.iter().rev() {
            self.key(m, false, 0);
        }
    }

    fn text(&mut self, t: &str) {
        for c in t.chars() {
            let mut buf = [0u16; 2];
            let units = c.encode_utf16(&mut buf);
            for down in [true, false] {
                unsafe {
                    let e = CGEventCreateKeyboardEvent(std::ptr::null(), 0, down);
                    if !e.is_null() {
                        CGEventSetFlags(e, 0);
                        CGEventKeyboardSetUnicodeString(e, units.len() as _, units.as_ptr());
                    }
                    post(e);
                }
            }
        }
    }

    fn scroll(&mut self, dx: i32, dy: i32) {
        unsafe { post(CGEventCreateScrollWheelEvent2(std::ptr::null(), kCGScrollEventUnitLine, 2, dy, dx, 0)) }
    }
}

impl Output for MacOutput {
    fn switch(&mut self, o: SwitchOut) {
        match o {
            SwitchOut::CmdDown => self.modifier(KVK_COMMAND, true, FLAG_COMMAND),
            SwitchOut::Tab { shift } => {
                let flags = FLAG_COMMAND | if shift { FLAG_SHIFT } else { 0 };
                self.key(KVK_TAB, true, flags);
                self.key(KVK_TAB, false, flags);
            }
            SwitchOut::CmdUp => self.modifier(KVK_COMMAND, false, 0),
        }
    }

    fn run(&mut self, a: &KnobAction, _ev: KnobEvent) {
        match a {
            // the switcher is driven by MacHub (SwitchOut), not run as an action
            KnobAction::Native | KnobAction::Nothing | KnobAction::Apps { .. } => {}
            KnobAction::Space { right } => {
                let k = if *right { KVK_RIGHT } else { KVK_LEFT };
                let flags = FLAG_CONTROL | FLAG_FN | FLAG_NUMPAD;
                self.key(k, true, flags);
                self.key(k, false, flags);
            }
            KnobAction::Volume(n) => self.aux(if *n > 0 { NX_SOUND_UP } else { NX_SOUND_DOWN }, n.unsigned_abs() as u32),
            KnobAction::Mute => self.aux(NX_MUTE, 1),
            KnobAction::Brightness(n) => {
                self.aux(if *n > 0 { NX_BRIGHTNESS_UP } else { NX_BRIGHTNESS_DOWN }, n.unsigned_abs() as u32)
            }
            KnobAction::Media(m) => self.aux(
                match m {
                    // macOS has no separate Stop key: play/pause is the closest
                    MediaKey::PlayPause | MediaKey::Stop => NX_PLAY,
                    MediaKey::Next => NX_NEXT,
                    MediaKey::Previous => NX_PREVIOUS,
                },
                1,
            ),
            KnobAction::Zoom(n) => self.chord(&[0x37], Some(if *n > 0 { KVK_EQUAL } else { KVK_MINUS }), FLAG_COMMAND),
            KnobAction::Scroll { dx, dy } => self.scroll(*dx, *dy),
            KnobAction::Keys(spec) => {
                if let Ok(c) = combo(spec) {
                    let mods: Vec<u16> = c.mod_keys.iter().flatten().copied().collect();
                    self.chord(&mods, c.key, c.flags);
                }
            }
            KnobAction::Text(t) => self.text(t),
            KnobAction::Run(cmd) => {
                let _ = std::process::Command::new("sh").arg("-c").arg(cmd).spawn();
            }
        }
    }
}
