use keyknob_knob::karabiner::{add_rule, has_rule, remove_rule, rule, Karabiner, RULE_DESCRIPTION};
use serde_json::{json, Value};
use std::path::PathBuf;

fn home(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("keyknob-karabiner-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn theirs() -> Value {
    json!({ "description": "Caps Lock to Escape", "manipulators": [] })
}

fn config() -> Value {
    json!({
        "global": { "show_in_menu_bar": true },
        "profiles": [
            { "name": "Work", "selected": false, "complex_modifications": { "rules": [] } },
            { "name": "Home", "selected": true, "complex_modifications": { "rules": [theirs()] }, "devices": [{ "x": 1 }] }
        ]
    })
}

#[test]
fn rule_maps_f16_to_fn_on_the_f75_only() {
    let r = rule();
    let m = &r["manipulators"][0];
    assert_eq!(m["from"]["key_code"], "f16");
    assert_eq!(m["to"][0]["key_code"], "fn");
    assert_eq!(m["conditions"][0]["type"], "device_if");
    let ids = m["conditions"][0]["identifiers"].as_array().unwrap();
    assert!(ids.contains(&json!({ "vendor_id": 0x258a, "product_id": 0x010c })), "cable");
    assert!(ids.contains(&json!({ "vendor_id": 0x3554, "product_id": 0xfa09 })), "2.4G");
}

#[test]
fn add_goes_into_the_selected_profile_and_keeps_the_rest() {
    let mut c = config();
    assert!(!has_rule(&c));
    add_rule(&mut c).unwrap();
    assert!(has_rule(&c));
    let rules = c["profiles"][1]["complex_modifications"]["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 2);
    assert_eq!(rules[0]["description"], RULE_DESCRIPTION);
    assert_eq!(rules[1], theirs());
    assert_eq!(c["profiles"][0]["complex_modifications"]["rules"], json!([]), "other profile untouched");
    assert_eq!(c["profiles"][1]["devices"], json!([{ "x": 1 }]));
    assert_eq!(c["global"], json!({ "show_in_menu_bar": true }));
    // twice = still one copy
    add_rule(&mut c).unwrap();
    assert_eq!(c["profiles"][1]["complex_modifications"]["rules"].as_array().unwrap().len(), 2);
}

#[test]
fn remove_takes_out_only_ours() {
    let mut c = config();
    add_rule(&mut c).unwrap();
    assert!(remove_rule(&mut c));
    assert_eq!(c, config());
    assert!(!remove_rule(&mut c));
}

#[test]
fn add_works_on_a_bare_config() {
    let mut c = json!({});
    add_rule(&mut c).unwrap();
    assert!(has_rule(&c));
    assert_eq!(c["profiles"][0]["selected"], true);
}

#[test]
fn install_and_remove_on_disk() {
    let h = home("disk");
    let k = Karabiner::for_home(&h);
    let s = k.status(true);
    assert!(!s.config_found && !s.rule_installed);

    std::fs::create_dir_all(&k.dir).unwrap();
    std::fs::write(k.config_path(), serde_json::to_string(&config()).unwrap()).unwrap();
    k.install().unwrap();
    assert!(k.status(true).rule_installed);
    assert!(k.dir.join("assets/complex_modifications/keyknob.json").exists());
    let backup: Value = serde_json::from_str(&std::fs::read_to_string(k.dir.join("karabiner.json.keyknob-backup")).unwrap()).unwrap();
    assert_eq!(backup, config(), "backup is the file as it was before Keyknob touched it");

    k.remove().unwrap();
    let after: Value = serde_json::from_str(&std::fs::read_to_string(k.config_path()).unwrap()).unwrap();
    assert_eq!(after, config());
    assert!(!k.dir.join("assets/complex_modifications/keyknob.json").exists());
}

#[test]
fn install_without_a_config_creates_one() {
    let h = home("fresh");
    let k = Karabiner::for_home(&h);
    k.install().unwrap();
    assert!(k.status(false).rule_installed);
}

#[test]
fn unreadable_config_is_left_alone_but_the_rule_file_is_offered() {
    let h = home("comments");
    let k = Karabiner::for_home(&h);
    std::fs::create_dir_all(&k.dir).unwrap();
    let text = "// my notes\n{ \"profiles\": [] }";
    std::fs::write(k.config_path(), text).unwrap();
    let e = k.install().unwrap_err();
    assert!(e.contains("Add predefined rule"), "{e}");
    assert_eq!(std::fs::read_to_string(k.config_path()).unwrap(), text);
    assert!(k.dir.join("assets/complex_modifications/keyknob.json").exists());
    assert!(k.status(true).problem.is_some());
}
