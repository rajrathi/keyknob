//! The 4-byte action stored in each key-matrix slot.
//!
//! `from_bytes` only returns a structured variant when re-encoding reproduces
//! the input exactly; anything else is kept as `Unknown` so it survives a
//! read-modify-write untouched.

use crate::Error;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Mods(pub u8);

impl Mods {
    pub const CTRL: u8 = 0x01;
    pub const SHIFT: u8 = 0x02;
    pub const ALT: u8 = 0x04;
    pub const WIN: u8 = 0x08;
    pub const RCTRL: u8 = 0x10;
    pub const RSHIFT: u8 = 0x20;
    pub const RALT: u8 = 0x40;
    pub const RWIN: u8 = 0x80;

    const NAMES: [(u8, &'static str, &'static str); 8] = [
        (Self::CTRL, "ctrl", "Ctrl"),
        (Self::SHIFT, "shift", "Shift"),
        (Self::ALT, "alt", "Alt"),
        (Self::WIN, "win", "Win"),
        (Self::RCTRL, "rctrl", "RCtrl"),
        (Self::RSHIFT, "rshift", "RShift"),
        (Self::RALT, "ralt", "RAlt"),
        (Self::RWIN, "rwin", "RWin"),
    ];

    fn from_name(s: &str) -> Option<u8> {
        Self::NAMES.iter().find(|(_, n, _)| *n == s).map(|(b, _, _)| *b)
    }

    fn labels(self) -> Vec<&'static str> {
        Self::NAMES.iter().filter(|(b, _, _)| self.0 & b != 0).map(|(_, _, l)| *l).collect()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    /// `00 00 00 00`
    Disabled,
    /// `00 mods 00 usage`
    Key { mods: Mods, usage: u8 },
    /// `01 n 00 00`
    Command(u8),
    /// `02 00 hi lo`
    Consumer(u16),
    /// `03 mode count index`
    Macro { mode: u8, count: u8, index: u8 },
    /// `05 btn 00 00`
    Mouse(u8),
    /// `07 00 00 fn`
    Firmware(u8),
    /// `08 a b c`
    FirmwareTriple(u8, u8, u8),
    /// `0d 00 00 00`
    Fn,
    /// Anything else, kept byte-exact.
    Unknown([u8; 4]),
}

impl Action {
    pub fn from_bytes(b: [u8; 4]) -> Action {
        match b {
            [0, 0, 0, 0] => Action::Disabled,
            [0, m, 0, u] => Action::Key { mods: Mods(m), usage: u },
            [1, n, 0, 0] => Action::Command(n),
            [2, 0, hi, lo] => Action::Consumer(u16::from_be_bytes([hi, lo])),
            [3, mode, count, index] => Action::Macro { mode, count, index },
            [5, btn, 0, 0] => Action::Mouse(btn),
            [7, 0, 0, f] => Action::Firmware(f),
            [8, a, b2, c] => Action::FirmwareTriple(a, b2, c),
            [0x0d, 0, 0, 0] => Action::Fn,
            other => Action::Unknown(other),
        }
    }

    pub fn to_bytes(&self) -> [u8; 4] {
        match *self {
            Action::Disabled => [0, 0, 0, 0],
            Action::Key { mods, usage } => [0, mods.0, 0, usage],
            Action::Command(n) => [1, n, 0, 0],
            Action::Consumer(u) => {
                let [hi, lo] = u.to_be_bytes();
                [2, 0, hi, lo]
            }
            Action::Macro { mode, count, index } => [3, mode, count, index],
            Action::Mouse(b) => [5, b, 0, 0],
            Action::Firmware(f) => [7, 0, 0, f],
            Action::FirmwareTriple(a, b, c) => [8, a, b, c],
            Action::Fn => [0x0d, 0, 0, 0],
            Action::Unknown(b) => b,
        }
    }

    /// Parses a CLI spec: `disabled`, `fn`, `key:[mod+…+]<name|0xNN>`,
    /// `consumer:0xNNNN`, `mouse:<1|2|4|8|16>`, `firmware:0xNN`, `raw:<8 hex>`.
    pub fn parse(spec: &str) -> Result<Action, Error> {
        let s = spec.trim().to_ascii_lowercase();
        let bad = || Error::Parse(format!("can't understand key action `{spec}`"));
        match s.as_str() {
            "disabled" => return Ok(Action::Disabled),
            "fn" => return Ok(Action::Fn),
            _ => {}
        }
        let (kind, arg) = s.split_once(':').ok_or_else(bad)?;
        match kind {
            "key" => {
                let mut parts: Vec<&str> = arg.split('+').collect();
                let last = parts.pop().ok_or_else(bad)?;
                let mut mods = 0u8;
                for p in parts {
                    mods |= Mods::from_name(p).ok_or_else(bad)?;
                }
                let usage = match Mods::from_name(last) {
                    // "key:ctrl" / "key:ctrl+shift" = bare modifier key(s)
                    Some(m) => {
                        mods |= m;
                        0
                    }
                    None => usage_from_name(last).or_else(|| parse_hex_u8(last)).ok_or_else(bad)?,
                };
                Ok(Action::Key { mods: Mods(mods), usage })
            }
            "consumer" => {
                let v = u16::from_str_radix(arg.trim_start_matches("0x"), 16).map_err(|_| bad())?;
                Ok(Action::Consumer(v))
            }
            "mouse" => match arg.parse::<u8>() {
                Ok(b @ (1 | 2 | 4 | 8 | 16)) => Ok(Action::Mouse(b)),
                _ => Err(bad()),
            },
            "firmware" => Ok(Action::Firmware(parse_hex_u8(arg).ok_or_else(bad)?)),
            "macro" => {
                let mut it = arg.split(':');
                let n: u16 = it.next().and_then(|n| n.parse().ok()).filter(|n| (1..=256).contains(n)).ok_or_else(bad)?;
                let mode = match it.next().unwrap_or("once") {
                    "once" => 1,
                    "held" => 2,
                    "toggle" => 4,
                    _ => return Err(bad()),
                };
                let count: u8 = match it.next() {
                    None => 1,
                    Some(c) => c.parse().ok().filter(|c| *c >= 1).ok_or_else(bad)?,
                };
                if it.next().is_some() {
                    return Err(bad());
                }
                Ok(Action::Macro { mode, count, index: (n - 1) as u8 })
            }
            "raw" => {
                let v = hex::decode(arg).map_err(|_| bad())?;
                let b: [u8; 4] = v.try_into().map_err(|_| bad())?;
                Ok(Action::from_bytes(b))
            }
            _ => Err(bad()),
        }
    }

    pub fn describe(&self) -> String {
        match *self {
            Action::Disabled => "Disabled".into(),
            Action::Key { mods, usage } => {
                let mut parts: Vec<String> = mods.labels().into_iter().map(String::from).collect();
                if usage != 0 || parts.is_empty() {
                    parts.push(usage_label(usage));
                }
                parts.join("+")
            }
            Action::Command(n) => format!("Command {n}"),
            Action::Consumer(u) => consumer_name(u)
                .map(String::from)
                .unwrap_or_else(|| format!("Consumer {u:#06x}")),
            Action::Macro { mode, count, index } => {
                let how = match mode {
                    1 => format!("play {count}×"),
                    2 => "repeat while held".into(),
                    4 => "toggle".into(),
                    m => format!("mode {m}"),
                };
                format!("Macro {} ({how})", index as u16 + 1)
            }
            Action::Mouse(b) => match b {
                1 => "Mouse Left".into(),
                2 => "Mouse Right".into(),
                4 => "Mouse Middle".into(),
                8 => "Mouse Back".into(),
                16 => "Mouse Forward".into(),
                b => format!("Mouse {b:#04x}"),
            },
            Action::Firmware(f) => match firmware_name(f) {
                Some(n) => format!("Firmware: {n}"),
                None => format!("Firmware {f:#04x}"),
            },
            Action::FirmwareTriple(a, b, c) => format!("Firmware {a:02x}{b:02x}{c:02x}"),
            Action::Fn => "Fn".into(),
            Action::Unknown(b) => format!("raw {}", hex::encode(b)),
        }
    }
}

fn parse_hex_u8(s: &str) -> Option<u8> {
    s.strip_prefix("0x").and_then(|h| u8::from_str_radix(h, 16).ok())
}

fn consumer_name(u: u16) -> Option<&'static str> {
    Some(match u {
        0xe9 => "Volume Up",
        0xea => "Volume Down",
        0xe2 => "Mute",
        0xcd => "Play/Pause",
        0xb5 => "Next Track",
        0xb6 => "Previous Track",
        0xb7 => "Stop",
        0x6f => "Brightness Up",
        0x70 => "Brightness Down",
        _ => return None,
    })
}

/// Firmware function numbers observed on sister boards (xx12ek/aula-f99-pro-hub).
fn firmware_name(f: u8) -> Option<&'static str> {
    Some(match f {
        0x01 => "Win lock",
        0x04 => "Factory reset",
        0x05 => "Bluetooth 1",
        0x06 => "Bluetooth 2",
        0x07 => "Bluetooth 3",
        0x08 => "2.4G",
        0x0a => "Game mode",
        0x0c => "Show battery",
        0x18 => "Windows mode",
        0x19 => "Android mode",
        0x1a => "macOS mode",
        0x1b => "Linux mode",
        0x1d => "Knob/mode key",
        _ => return None,
    })
}

const NAMED: &[(u8, &str)] = &[
    (0x28, "enter"),
    (0x29, "esc"),
    (0x2a, "backspace"),
    (0x2b, "tab"),
    (0x2c, "space"),
    (0x2d, "minus"),
    (0x2e, "equal"),
    (0x2f, "lbracket"),
    (0x30, "rbracket"),
    (0x31, "backslash"),
    (0x33, "semicolon"),
    (0x34, "quote"),
    (0x35, "grave"),
    (0x36, "comma"),
    (0x37, "dot"),
    (0x38, "slash"),
    (0x39, "capslock"),
    (0x46, "printscreen"),
    (0x47, "scrolllock"),
    (0x48, "pause"),
    (0x49, "insert"),
    (0x4a, "home"),
    (0x4b, "pageup"),
    (0x4c, "delete"),
    (0x4d, "end"),
    (0x4e, "pagedown"),
    (0x4f, "right"),
    (0x50, "left"),
    (0x51, "down"),
    (0x52, "up"),
    (0x65, "menu"),
    (0xe0, "lctrl"),
    (0xe1, "lshift"),
    (0xe2, "lalt"),
    (0xe3, "lgui"),
    (0xe4, "rctrl"),
    (0xe5, "rshift"),
    (0xe6, "ralt"),
    (0xe7, "rgui"),
];

const LETTERS: [&str; 26] = [
    "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r", "s",
    "t", "u", "v", "w", "x", "y", "z",
];
const DIGITS: [&str; 10] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"];
const FKEYS: [&str; 24] = [
    "f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9", "f10", "f11", "f12", "f13", "f14",
    "f15", "f16", "f17", "f18", "f19", "f20", "f21", "f22", "f23", "f24",
];

/// Lower-case name of a HID keyboard-page usage.
pub fn usage_name(u: u8) -> Option<&'static str> {
    match u {
        0x04..=0x1d => Some(LETTERS[(u - 0x04) as usize]),
        0x1e..=0x27 => Some(DIGITS[(u - 0x1e) as usize]),
        0x3a..=0x45 => Some(FKEYS[(u - 0x3a) as usize]),
        0x68..=0x73 => Some(FKEYS[(u - 0x68 + 12) as usize]),
        _ => NAMED.iter().find(|(c, _)| *c == u).map(|(_, n)| *n),
    }
}

pub fn usage_from_name(s: &str) -> Option<u8> {
    let s = s.to_ascii_lowercase();
    (0u8..=255).find(|&u| usage_name(u) == Some(s.as_str()))
}

fn usage_label(u: u8) -> String {
    let special = match u {
        0xe0 => Some("Left Ctrl"),
        0xe1 => Some("Left Shift"),
        0xe2 => Some("Left Alt"),
        0xe3 => Some("Left Win"),
        0xe4 => Some("Right Ctrl"),
        0xe5 => Some("Right Shift"),
        0xe6 => Some("Right Alt"),
        0xe7 => Some("Right Win"),
        0x4b => Some("PgUp"),
        0x4e => Some("PgDn"),
        0x39 => Some("Caps Lock"),
        _ => None,
    };
    if let Some(s) = special {
        return s.into();
    }
    match usage_name(u) {
        Some(n) => {
            let mut c = n.chars();
            match c.next() {
                Some(f) => f.to_ascii_uppercase().to_string() + c.as_str(),
                None => String::new(),
            }
        }
        None => format!("{u:#04x}"),
    }
}
