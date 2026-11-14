//! Linux key codes for what the knob actions type.

use keyknob_core::action::{Action, Mods};

pub const KEY_LEFTCTRL: u16 = 29;
pub const KEY_LEFTSHIFT: u16 = 42;
pub const KEY_LEFTALT: u16 = 56;
pub const KEY_LEFTMETA: u16 = 125;
pub const KEY_RIGHTCTRL: u16 = 97;
pub const KEY_RIGHTSHIFT: u16 = 54;
pub const KEY_RIGHTALT: u16 = 100;
pub const KEY_RIGHTMETA: u16 = 126;

const LETTERS: [u16; 26] = [
    30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50, 49, 24, 25, 16, 19, 31, 20, 22, 47, 17, 45, 21, 44,
];

/// HID keyboard-page usage → Linux key code (the kernel's hid_keyboard table, subset).
pub fn hid_to_linux(u: u8) -> Option<u16> {
    Some(match u {
        0x04..=0x1d => LETTERS[(u - 0x04) as usize],
        0x1e..=0x26 => (u - 0x1e) as u16 + 2, // 1..9
        0x27 => 11,                           // 0
        0x28 => 28,
        0x29 => 1,
        0x2a => 14,
        0x2b => 15,
        0x2c => 57,
        0x2d => 12,
        0x2e => 13,
        0x2f => 26,
        0x30 => 27,
        0x31 => 43,
        0x33 => 39,
        0x34 => 40,
        0x35 => 41,
        0x36 => 51,
        0x37 => 52,
        0x38 => 53,
        0x39 => 58,
        0x3a..=0x43 => (u - 0x3a) as u16 + 59, // F1..F10
        0x44 => 87,
        0x45 => 88,
        0x46 => 99,
        0x47 => 70,
        0x48 => 119,
        0x49 => 110,
        0x4a => 102,
        0x4b => 104,
        0x4c => 111,
        0x4d => 107,
        0x4e => 109,
        0x4f => 106,
        0x50 => 105,
        0x51 => 108,
        0x52 => 103,
        0x65 => 127,
        0x68..=0x73 => (u - 0x68) as u16 + 183, // F13..F24
        0xe0 => KEY_LEFTCTRL,
        0xe1 => KEY_LEFTSHIFT,
        0xe2 => KEY_LEFTALT,
        0xe3 => KEY_LEFTMETA,
        0xe4 => KEY_RIGHTCTRL,
        0xe5 => KEY_RIGHTSHIFT,
        0xe6 => KEY_RIGHTALT,
        0xe7 => KEY_RIGHTMETA,
        _ => return None,
    })
}

fn mod_codes(m: Mods) -> Vec<u16> {
    [
        (Mods::CTRL, KEY_LEFTCTRL),
        (Mods::SHIFT, KEY_LEFTSHIFT),
        (Mods::ALT, KEY_LEFTALT),
        (Mods::WIN, KEY_LEFTMETA),
        (Mods::RCTRL, KEY_RIGHTCTRL),
        (Mods::RSHIFT, KEY_RIGHTSHIFT),
        (Mods::RALT, KEY_RIGHTALT),
        (Mods::RWIN, KEY_RIGHTMETA),
    ]
    .iter()
    .filter(|(b, _)| m.0 & b != 0)
    .map(|(_, c)| *c)
    .collect()
}

/// Key codes to press, in order (modifiers first), for a spec like `ctrl+tab`.
pub fn combo(spec: &str) -> Result<Vec<u16>, String> {
    match Action::parse(&format!("key:{spec}")).map_err(|e| e.to_string())? {
        Action::Key { mods, usage } => {
            let mut v = mod_codes(mods);
            if usage != 0 {
                v.push(hid_to_linux(usage).ok_or_else(|| format!("can't type usage {usage:#04x}"))?);
            }
            Ok(v)
        }
        Action::Disabled => Err("empty shortcut".into()),
        a => Err(format!("`{}` is not a keyboard shortcut", a.describe())),
    }
}

/// US layout: character → (key code, needs shift).
pub fn char_key(c: char) -> Option<(u16, bool)> {
    let shifted = |base: char| char_key(base).map(|(k, _)| (k, true));
    match c {
        'a'..='z' => Some((LETTERS[(c as u8 - b'a') as usize], false)),
        'A'..='Z' => Some((LETTERS[(c as u8 - b'A') as usize], true)),
        '1'..='9' => Some(((c as u8 - b'1') as u16 + 2, false)),
        '0' => Some((11, false)),
        ' ' => Some((57, false)),
        '\n' => Some((28, false)),
        '\t' => Some((15, false)),
        '-' => Some((12, false)),
        '=' => Some((13, false)),
        '[' => Some((26, false)),
        ']' => Some((27, false)),
        '\\' => Some((43, false)),
        ';' => Some((39, false)),
        '\'' => Some((40, false)),
        '`' => Some((41, false)),
        ',' => Some((51, false)),
        '.' => Some((52, false)),
        '/' => Some((53, false)),
        '!' => shifted('1'),
        '@' => shifted('2'),
        '#' => shifted('3'),
        '$' => shifted('4'),
        '%' => shifted('5'),
        '^' => shifted('6'),
        '&' => shifted('7'),
        '*' => shifted('8'),
        '(' => shifted('9'),
        ')' => shifted('0'),
        '_' => shifted('-'),
        '+' => shifted('='),
        '{' => shifted('['),
        '}' => shifted(']'),
        '|' => shifted('\\'),
        ':' => shifted(';'),
        '"' => shifted('\''),
        '~' => shifted('`'),
        '<' => shifted(','),
        '>' => shifted('.'),
        '?' => shifted('/'),
        _ => None,
    }
}
