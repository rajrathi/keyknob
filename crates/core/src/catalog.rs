//! What the key picker offers, grouped. Each item is a label plus an
//! `Action::parse` spec.

use crate::action::Action;
use serde::Serialize;

#[derive(Serialize, Clone, Debug)]
pub struct CatalogItem {
    pub label: String,
    pub spec: String,
    /// The 4 bytes this item stores, as hex (to highlight a key's current function).
    pub hex: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct CatalogGroup {
    pub name: &'static str,
    pub items: Vec<CatalogItem>,
}

fn item(spec: &str) -> CatalogItem {
    let a = Action::parse(spec).expect("catalog spec must parse");
    let d = a.describe();
    let label = d.strip_prefix("Firmware: ").map(str::to_string).unwrap_or(d);
    CatalogItem { label, spec: spec.to_string(), hex: hex::encode(a.to_bytes()) }
}

fn group(name: &'static str, specs: impl IntoIterator<Item = String>) -> CatalogGroup {
    CatalogGroup { name, items: specs.into_iter().map(|s| item(&s)).collect() }
}

fn keys(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| format!("key:{n}")).collect()
}

pub fn catalog() -> Vec<CatalogGroup> {
    let letters_numbers = ('a'..='z')
        .map(|c| format!("key:{c}"))
        .chain(['1', '2', '3', '4', '5', '6', '7', '8', '9', '0'].map(|c| format!("key:{c}")));
    vec![
        group("Letters & numbers", letters_numbers),
        group("Function keys", (1..=24).map(|n| format!("key:f{n}"))),
        group(
            "Editing & navigation",
            keys(&[
                "esc", "enter", "backspace", "tab", "space", "capslock", "insert", "delete", "home",
                "end", "pageup", "pagedown", "up", "down", "left", "right", "printscreen",
                "scrolllock", "pause", "menu",
            ]),
        ),
        group(
            "Symbols",
            keys(&[
                "minus", "equal", "lbracket", "rbracket", "backslash", "semicolon", "quote", "grave",
                "comma", "dot", "slash",
            ]),
        ),
        group(
            "Modifiers",
            keys(&["ctrl", "shift", "alt", "win", "rctrl", "rshift", "ralt", "rwin"]),
        ),
        group(
            "Media",
            ["00e9", "00ea", "00e2", "00cd", "00b5", "00b6", "00b7", "006f", "0070"]
                .map(|c| format!("consumer:0x{c}")),
        ),
        group("Mouse", [1, 2, 4, 8, 16].map(|b| format!("mouse:{b}"))),
        group(
            "Keyboard functions",
            ["01", "05", "06", "07", "08", "0a", "18", "19", "1a", "1b", "1d"]
                .map(|f| format!("firmware:0x{f}")),
        ),
        group("Special", ["disabled".to_string(), "fn".to_string()]),
    ]
}
