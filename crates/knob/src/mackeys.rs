//! macOS key codes and event encodings the knob helper needs, kept free of
//! any macOS API so they can be tested anywhere.

use keyknob_core::action::{Action, Mods};

/// `kVK_F15`: what the knob press sends once Keyknob handles it.
pub const KVK_F15: u16 = 0x71;
/// NSEvent subtype of media/volume/brightness key events (`NX_SUBTYPE_AUX_CONTROL_BUTTONS`).
pub const SUBTYPE_AUX_CONTROL: i16 = 8;
/// `NSEventTypeSystemDefined` / `NX_SYSDEFINED`.
pub const EVENT_SYSTEM_DEFINED: u32 = 14;

// NX_KEYTYPE_* (IOKit/hidsystem/ev_keymap.h)
pub const NX_SOUND_UP: u32 = 0;
pub const NX_SOUND_DOWN: u32 = 1;
pub const NX_BRIGHTNESS_UP: u32 = 2;
pub const NX_BRIGHTNESS_DOWN: u32 = 3;
pub const NX_MUTE: u32 = 7;
pub const NX_PLAY: u32 = 16;
pub const NX_NEXT: u32 = 17;
pub const NX_PREVIOUS: u32 = 18;

// CGEventFlags
pub const FLAG_SHIFT: u64 = 0x0002_0000;
pub const FLAG_CONTROL: u64 = 0x0004_0000;
pub const FLAG_OPTION: u64 = 0x0008_0000;
pub const FLAG_COMMAND: u64 = 0x0010_0000;
/// Carried by real arrow keys; Mission Control's ⌃←/⌃→ need them too.
pub const FLAG_NUMPAD: u64 = 0x0020_0000;
pub const FLAG_FN: u64 = 0x0080_0000;

pub const KVK_LEFT: u16 = 0x7b;
pub const KVK_RIGHT: u16 = 0x7c;
pub const KVK_COMMAND: u16 = 0x37;
pub const KVK_TAB: u16 = 0x30;

/// Marks events Keyknob posts, so its own tap lets them through ("KKNB").
pub const OWN_EVENT_TAG: i64 = 0x4b4b_4e42;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AuxKey {
    pub key: u32,
    pub down: bool,
    pub repeat: bool,
}

/// Decodes `data1` of an aux-control system-defined event.
pub fn decode_aux(data1: i64) -> AuxKey {
    let d = data1 as u64;
    let key = ((d >> 16) & 0xffff) as u32;
    let flags = d & 0xffff;
    AuxKey { key, down: (flags >> 8) & 0xff == 0x0a, repeat: flags & 1 == 1 }
}

/// `data1` for posting an aux-control key press (`down`) or release.
pub fn encode_aux(key: u32, down: bool) -> i64 {
    ((key as i64) << 16) | ((if down { 0x0a } else { 0x0b }) << 8)
}

/// `modifierFlags` that go with an aux-control event.
pub fn aux_modifier_flags(down: bool) -> u64 {
    if down {
        0xa00
    } else {
        0xb00
    }
}

const LETTERS: [u16; 26] = [
    0x00, 0x0b, 0x08, 0x02, 0x0e, 0x03, 0x05, 0x04, 0x22, 0x26, 0x28, 0x25, 0x2e, 0x2d, 0x1f, 0x23, 0x0c, 0x0f,
    0x01, 0x11, 0x20, 0x09, 0x0d, 0x07, 0x10, 0x06,
];
const DIGITS: [u16; 10] = [0x12, 0x13, 0x14, 0x15, 0x17, 0x16, 0x1a, 0x1c, 0x19, 0x1d]; // 1..9, 0
const FKEYS: [u16; 20] = [
    0x7a, 0x78, 0x63, 0x76, 0x60, 0x61, 0x62, 0x64, 0x65, 0x6d, 0x67, 0x6f, // F1..F12
    0x69, 0x6b, 0x71, 0x6a, 0x40, 0x4f, 0x50, 0x5a, // F13..F20
];

/// HID keyboard-page usage → macOS virtual key code (`kVK_*`), ANSI layout.
pub fn hid_to_kvk(u: u8) -> Option<u16> {
    Some(match u {
        0x04..=0x1d => LETTERS[(u - 0x04) as usize],
        0x1e..=0x27 => DIGITS[(u - 0x1e) as usize],
        0x28 => 0x24, // return
        0x29 => 0x35, // escape
        0x2a => 0x33, // backspace ("delete")
        0x2b => 0x30, // tab
        0x2c => 0x31, // space
        0x2d => 0x1b, // -
        0x2e => 0x18, // =
        0x2f => 0x21, // [
        0x30 => 0x1e, // ]
        0x31 => 0x2a, // \
        0x33 => 0x29, // ;
        0x34 => 0x27, // '
        0x35 => 0x32, // `
        0x36 => 0x2b, // ,
        0x37 => 0x2f, // .
        0x38 => 0x2c, // /
        0x39 => 0x39, // caps lock
        0x3a..=0x45 => FKEYS[(u - 0x3a) as usize],
        0x46 => 0x69, // print screen = F13 on a Mac
        0x47 => 0x6b, // scroll lock = F14
        0x48 => 0x71, // pause = F15
        0x49 => 0x72, // insert = help
        0x4a => 0x73, // home
        0x4b => 0x74, // page up
        0x4c => 0x75, // forward delete
        0x4d => 0x77, // end
        0x4e => 0x79, // page down
        0x4f => 0x7c, // right
        0x50 => 0x7b, // left
        0x51 => 0x7d, // down
        0x52 => 0x7e, // up
        0x65 => 0x6e, // menu
        0x68..=0x6f => FKEYS[(u - 0x68 + 12) as usize], // F13..F20
        0xe0 => 0x3b,
        0xe1 => 0x38,
        0xe2 => 0x3a,
        0xe3 => 0x37,
        0xe4 => 0x3e,
        0xe5 => 0x3c,
        0xe6 => 0x3d,
        0xe7 => 0x36,
        _ => return None,
    })
}

/// Keyknob modifiers → CGEventFlags (Alt = Option, Win = Command).
pub fn mods_to_flags(m: Mods) -> u64 {
    let mut f = 0;
    if m.0 & (Mods::CTRL | Mods::RCTRL) != 0 {
        f |= FLAG_CONTROL;
    }
    if m.0 & (Mods::SHIFT | Mods::RSHIFT) != 0 {
        f |= FLAG_SHIFT;
    }
    if m.0 & (Mods::ALT | Mods::RALT) != 0 {
        f |= FLAG_OPTION;
    }
    if m.0 & (Mods::WIN | Mods::RWIN) != 0 {
        f |= FLAG_COMMAND;
    }
    f
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MacCombo {
    /// Modifier keys to hold, in press order.
    pub mod_keys: [Option<u16>; 4],
    pub key: Option<u16>,
    pub flags: u64,
}

/// A shortcut spec like `win+shift+4` (Command+Shift+4) as macOS key presses.
pub fn combo(spec: &str) -> Result<MacCombo, String> {
    match Action::parse(&format!("key:{spec}")).map_err(|e| e.to_string())? {
        Action::Key { mods, usage } => {
            let flags = mods_to_flags(mods);
            let mut mod_keys = [None; 4];
            for (i, (flag, kvk)) in [(FLAG_CONTROL, 0x3b), (FLAG_OPTION, 0x3a), (FLAG_SHIFT, 0x38), (FLAG_COMMAND, 0x37)].iter().enumerate() {
                if flags & flag != 0 {
                    mod_keys[i] = Some(*kvk);
                }
            }
            let key = if usage == 0 {
                None
            } else {
                Some(hid_to_kvk(usage).ok_or_else(|| format!("can't type usage {usage:#04x} on macOS"))?)
            };
            Ok(MacCombo { mod_keys, key, flags })
        }
        Action::Disabled => Err("empty shortcut".into()),
        a => Err(format!("`{}` is not a keyboard shortcut", a.describe())),
    }
}

/// Which of Shift, Ctrl, Alt (Option), Win (Command) the flags hold.
pub fn held(flags: u64) -> [bool; 4] {
    [flags & FLAG_SHIFT != 0, flags & FLAG_CONTROL != 0, flags & FLAG_OPTION != 0, flags & FLAG_COMMAND != 0]
}
