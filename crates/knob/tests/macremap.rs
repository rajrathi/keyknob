use keyknob_knob::macremap::{load, Change, GlobeKey, MacRemap, FROM_KEYS, TO_KEYS};
use serde_json::{json, Value};

fn remap() -> MacRemap {
    MacRemap { swap_command_option: true, globe: vec![GlobeKey::KnobPress, GlobeKey::CapsLock], ..MacRemap::default() }
}

fn pairs(ms: &[Value]) -> Vec<(String, String)> {
    ms.iter()
        .map(|m| (m["from"]["key_code"].as_str().unwrap().to_string(), m["to"][0]["key_code"].as_str().unwrap().to_string()))
        .collect()
}

#[test]
fn default_changes_nothing() {
    assert!(MacRemap::default().manipulators().unwrap().is_empty());
}

#[test]
fn swap_globe_and_custom_changes() {
    let mut r = remap();
    r.changes.push(Change { from: "right_control".into(), to: "right_command".into() });
    let ms = r.manipulators().unwrap();
    assert_eq!(
        pairs(&ms),
        [
            ("left_command", "left_option"),
            ("left_option", "left_command"),
            ("f15", "fn"),
            ("caps_lock", "fn"),
            ("right_control", "right_command"),
        ]
        .map(|(a, b)| (a.to_string(), b.to_string()))
    );
    for m in &ms {
        assert_eq!(m["type"], "basic");
        assert_eq!(m["from"]["modifiers"], json!({ "optional": ["any"] }));
        let ids = m["conditions"][0]["identifiers"].as_array().unwrap();
        assert!(ids.contains(&json!({ "vendor_id": 0x258a, "product_id": 0x010c })), "only the F75 (cable)");
        assert!(ids.contains(&json!({ "vendor_id": 0x3554, "product_id": 0xfa09 })), "only the F75 (2.4G)");
        assert!(ids.contains(&json!({ "vendor_id": 0x3554, "product_id": 0xfa07 })), "only the F75 (Bluetooth)");
    }
}

#[test]
fn a_key_can_only_be_changed_once() {
    let mut r = remap();
    r.changes.push(Change { from: "caps_lock".into(), to: "escape".into() });
    let e = r.manipulators().unwrap_err();
    assert!(e.contains("Caps Lock"), "{e}");

    let mut r = remap();
    r.changes.push(Change { from: "left_command".into(), to: "a".into() });
    assert!(r.manipulators().is_err(), "Win is already swapped");
}

#[test]
fn unknown_keys_are_refused() {
    let mut r = MacRemap::default();
    r.changes.push(Change { from: "nope".into(), to: "a".into() });
    assert!(r.manipulators().is_err());
    let mut r = MacRemap::default();
    r.changes.push(Change { from: "a".into(), to: "rm -rf".into() });
    assert!(r.manipulators().is_err());
}

#[test]
fn disabling_a_key_uses_vk_none() {
    let mut r = MacRemap::default();
    r.changes.push(Change { from: "caps_lock".into(), to: "vk_none".into() });
    assert_eq!(pairs(&r.manipulators().unwrap()), vec![("caps_lock".to_string(), "vk_none".to_string())]);
}

#[test]
fn key_lists() {
    assert!(FROM_KEYS.iter().any(|k| k.code == "f15" && k.label.contains("Knob")));
    assert!(TO_KEYS.iter().any(|k| k.code == "fn"));
    assert!(!FROM_KEYS.iter().any(|k| k.code == "fn"), "the F75 can't send fn");
    let mut codes: Vec<&str> = TO_KEYS.iter().map(|k| k.code).collect();
    codes.sort();
    let n = codes.len();
    codes.dedup();
    assert_eq!(codes.len(), n, "no duplicate codes");
}

#[test]
fn json_shape_and_load() {
    let r = remap();
    let v = serde_json::to_value(&r).unwrap();
    assert_eq!(v["globe"], json!(["knob_press", "caps_lock"]));
    assert_eq!(v["swapCommandOption"], true);

    let dir = std::env::temp_dir().join(format!("keyknob-macremap-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let p = dir.join("mac-keys.json");
    assert_eq!(load(&p), (MacRemap::default(), None), "missing file = defaults, no warning");
    r.save(&p).unwrap();
    assert_eq!(load(&p), (r, None));
    std::fs::write(&p, "{ broken").unwrap();
    let (c, w) = load(&p);
    assert_eq!(c, MacRemap::default());
    assert!(w.unwrap().contains("mac-keys.json"));
}
