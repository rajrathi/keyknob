//! Mac-only key changes for the F75. They live on the Mac (this file plus a
//! Karabiner-Elements rule), never in the keyboard, so the keyboard keeps one
//! neutral PC layout and every other computer is unaffected.

use crate::hub::KNOWN_IDS;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

pub const FORMAT: u32 = 1;

/// A key by its Karabiner name, with what it's called.
#[derive(Serialize, Clone, Copy, Debug)]
pub struct KeyName {
    pub code: &'static str,
    pub label: &'static str,
}

const fn k(code: &'static str, label: &'static str) -> KeyName {
    KeyName { code, label }
}

/// Keys the F75 sends (keyboard in Windows mode), labelled as printed.
pub const FROM_KEYS: &[KeyName] = &[
    k("f15", "Knob press (when Keyknob handles it)"),
    k("caps_lock", "Caps Lock"),
    k("left_control", "Left Ctrl"),
    k("left_command", "Win"),
    k("left_option", "Alt"),
    k("right_control", "Right Ctrl"),
    k("left_shift", "Left Shift"),
    k("right_shift", "Right Shift"),
    k("escape", "Esc"),
    k("grave_accent_and_tilde", "` ~"),
    k("tab", "Tab"),
    k("delete_or_backspace", "Backspace"),
    k("return_or_enter", "Enter"),
    k("spacebar", "Space"),
    k("delete_forward", "Del"),
    k("page_up", "PgUp"),
    k("page_down", "PgDn"),
    k("end", "End"),
    k("up_arrow", "↑"),
    k("down_arrow", "↓"),
    k("left_arrow", "←"),
    k("right_arrow", "→"),
    k("f1", "F1"), k("f2", "F2"), k("f3", "F3"), k("f4", "F4"), k("f5", "F5"), k("f6", "F6"),
    k("f7", "F7"), k("f8", "F8"), k("f9", "F9"), k("f10", "F10"), k("f11", "F11"), k("f12", "F12"),
    k("hyphen", "-"), k("equal_sign", "="), k("open_bracket", "["), k("close_bracket", "]"),
    k("backslash", "\\"), k("semicolon", ";"), k("quote", "'"), k("comma", ","), k("period", "."), k("slash", "/"),
    k("a", "A"), k("b", "B"), k("c", "C"), k("d", "D"), k("e", "E"), k("f", "F"), k("g", "G"), k("h", "H"),
    k("i", "I"), k("j", "J"), k("k", "K"), k("l", "L"), k("m", "M"), k("n", "N"), k("o", "O"), k("p", "P"),
    k("q", "Q"), k("r", "R"), k("s", "S"), k("t", "T"), k("u", "U"), k("v", "V"), k("w", "W"), k("x", "X"),
    k("y", "Y"), k("z", "Z"),
    k("1", "1"), k("2", "2"), k("3", "3"), k("4", "4"), k("5", "5"), k("6", "6"), k("7", "7"), k("8", "8"),
    k("9", "9"), k("0", "0"),
];

/// What a key can become on the Mac, in Mac terms.
pub const TO_KEYS: &[KeyName] = &[
    k("fn", "🌐 Globe (fn)"),
    k("left_command", "⌘ Command"),
    k("left_option", "⌥ Option"),
    k("left_control", "⌃ Control"),
    k("left_shift", "⇧ Shift"),
    k("right_command", "⌘ Right Command"),
    k("right_option", "⌥ Right Option"),
    k("right_control", "⌃ Right Control"),
    k("right_shift", "⇧ Right Shift"),
    k("caps_lock", "⇪ Caps Lock"),
    k("escape", "Esc"),
    k("tab", "Tab"),
    k("delete_or_backspace", "Delete (backspace)"),
    k("delete_forward", "Forward Delete"),
    k("return_or_enter", "Return"),
    k("spacebar", "Space"),
    k("home", "Home"),
    k("end", "End"),
    k("page_up", "Page Up"),
    k("page_down", "Page Down"),
    k("up_arrow", "↑"), k("down_arrow", "↓"), k("left_arrow", "←"), k("right_arrow", "→"),
    k("f1", "F1"), k("f2", "F2"), k("f3", "F3"), k("f4", "F4"), k("f5", "F5"), k("f6", "F6"),
    k("f7", "F7"), k("f8", "F8"), k("f9", "F9"), k("f10", "F10"), k("f11", "F11"), k("f12", "F12"),
    k("f13", "F13"), k("f14", "F14"), k("f16", "F16"), k("f17", "F17"), k("f18", "F18"), k("f19", "F19"),
    k("grave_accent_and_tilde", "` ~"), k("hyphen", "-"), k("equal_sign", "="), k("open_bracket", "["),
    k("close_bracket", "]"), k("backslash", "\\"), k("semicolon", ";"), k("quote", "'"), k("comma", ","),
    k("period", "."), k("slash", "/"),
    k("a", "A"), k("b", "B"), k("c", "C"), k("d", "D"), k("e", "E"), k("f", "F"), k("g", "G"), k("h", "H"),
    k("i", "I"), k("j", "J"), k("k", "K"), k("l", "L"), k("m", "M"), k("n", "N"), k("o", "O"), k("p", "P"),
    k("q", "Q"), k("r", "R"), k("s", "S"), k("t", "T"), k("u", "U"), k("v", "V"), k("w", "W"), k("x", "X"),
    k("y", "Y"), k("z", "Z"),
    k("1", "1"), k("2", "2"), k("3", "3"), k("4", "4"), k("5", "5"), k("6", "6"), k("7", "7"), k("8", "8"),
    k("9", "9"), k("0", "0"),
    k("vk_none", "Nothing (turn the key off)"),
];

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum GlobeKey {
    /// F15, which the knob press sends once Keyknob handles the press.
    KnobPress,
    CapsLock,
    RightCtrl,
}

impl GlobeKey {
    pub fn code(self) -> &'static str {
        match self {
            GlobeKey::KnobPress => "f15",
            GlobeKey::CapsLock => "caps_lock",
            GlobeKey::RightCtrl => "right_control",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct Change {
    pub from: String,
    pub to: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct MacRemap {
    pub format: u32,
    /// Win ↔ Alt, so the bottom row reads Control, Option, Command.
    pub swap_command_option: bool,
    /// Keys that act as Globe (fn).
    pub globe: Vec<GlobeKey>,
    pub changes: Vec<Change>,
}

impl Default for MacRemap {
    fn default() -> Self {
        MacRemap { format: FORMAT, swap_command_option: false, globe: vec![], changes: vec![] }
    }
}

fn from_label(code: &str) -> Option<&'static str> {
    FROM_KEYS.iter().find(|k| k.code == code).map(|k| k.label)
}

fn manipulator(from: &str, to: &str) -> Value {
    let ids: Vec<Value> = KNOWN_IDS.iter().map(|(v, p)| json!({ "vendor_id": v, "product_id": p })).collect();
    json!({
        "type": "basic",
        "from": { "key_code": from, "modifiers": { "optional": ["any"] } },
        "to": [{ "key_code": to }],
        "conditions": [{ "type": "device_if", "identifiers": ids }]
    })
}

impl MacRemap {
    /// `(from, to)` pairs in rule order, checked: known keys, each key changed once.
    pub fn pairs(&self) -> Result<Vec<(String, String)>, String> {
        let mut out: Vec<(String, String)> = Vec::new();
        if self.swap_command_option {
            out.push(("left_command".into(), "left_option".into()));
            out.push(("left_option".into(), "left_command".into()));
        }
        for g in &self.globe {
            out.push((g.code().into(), "fn".into()));
        }
        for c in &self.changes {
            let label = from_label(&c.from).ok_or_else(|| format!("unknown key `{}`", c.from))?;
            if !TO_KEYS.iter().any(|k| k.code == c.to) {
                return Err(format!("{label} can't become `{}`", c.to));
            }
            out.push((c.from.clone(), c.to.clone()));
        }
        for (i, (from, _)) in out.iter().enumerate() {
            if out[..i].iter().any(|(f, _)| f == from) {
                let label = from_label(from).unwrap_or(from);
                return Err(format!("{label} is changed twice; keep one change per key"));
            }
        }
        Ok(out)
    }

    /// Karabiner manipulators, limited to the F75's USB IDs.
    pub fn manipulators(&self) -> Result<Vec<Value>, String> {
        Ok(self.pairs()?.iter().map(|(f, t)| manipulator(f, t)).collect())
    }

    /// Writes atomically (temp file + rename).
    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let tmp = path.with_extension("json.tmp");
        let body = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, body).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// Missing file = defaults (no warning); a broken one = defaults plus a warning.
pub fn load(path: &Path) -> (MacRemap, Option<String>) {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (MacRemap::default(), None),
        Err(e) => return (MacRemap::default(), Some(format!("mac-keys.json: {e}"))),
    };
    match serde_json::from_str::<MacRemap>(&text) {
        Ok(c) if c.format == FORMAT => (c, None),
        Ok(c) => (MacRemap::default(), Some(format!("mac-keys.json: unsupported format {}", c.format))),
        Err(e) => (MacRemap::default(), Some(format!("mac-keys.json: {e}"))),
    }
}
