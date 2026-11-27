use keyknob_knob::karabiner::{add_rule, ensure_bluetooth_modified, has_rule, installed_rule, remove_rule, rule, Karabiner, RULE_DESCRIPTION};
use keyknob_knob::macremap::{GlobeKey, MacRemap};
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

fn mac() -> MacRemap {
    MacRemap { swap_command_option: true, globe: vec![GlobeKey::KnobPress], ..MacRemap::default() }
}

fn our_rule() -> Value {
    rule(&mac()).unwrap().unwrap()
}

#[test]
fn rule_holds_every_mac_change() {
    let r = our_rule();
    assert_eq!(r["description"], RULE_DESCRIPTION);
    assert_eq!(r["manipulators"].as_array().unwrap().len(), 3);
    assert_eq!(rule(&MacRemap::default()).unwrap(), None, "nothing to change = no rule");
}

#[test]
fn add_goes_into_the_selected_profile_and_keeps_the_rest() {
    let mut c = config();
    assert!(!has_rule(&c));
    add_rule(&mut c, our_rule()).unwrap();
    assert!(has_rule(&c));
    let rules = c["profiles"][1]["complex_modifications"]["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 2);
    assert_eq!(rules[0]["description"], RULE_DESCRIPTION);
    assert_eq!(rules[1], theirs());
    assert_eq!(c["profiles"][0]["complex_modifications"]["rules"], json!([]), "other profile untouched");
    assert_eq!(c["profiles"][1]["devices"], json!([{ "x": 1 }]));
    assert_eq!(c["global"], json!({ "show_in_menu_bar": true }));
    // again = replaced, not duplicated
    add_rule(&mut c, our_rule()).unwrap();
    assert_eq!(c["profiles"][1]["complex_modifications"]["rules"].as_array().unwrap().len(), 2);
    assert_eq!(installed_rule(&c), Some(our_rule()));
}

#[test]
fn remove_takes_out_only_ours() {
    let mut c = config();
    add_rule(&mut c, our_rule()).unwrap();
    assert!(remove_rule(&mut c));
    assert_eq!(c, config());
    assert!(!remove_rule(&mut c));
}

#[test]
fn add_works_on_a_bare_config() {
    let mut c = json!({});
    add_rule(&mut c, our_rule()).unwrap();
    assert!(has_rule(&c));
    assert_eq!(c["profiles"][0]["selected"], true);
}

#[test]
fn apply_and_clear_on_disk() {
    let h = home("disk");
    let k = Karabiner::for_home(&h);
    let s = k.status(true, &mac());
    assert!(!s.config_found && !s.rule_installed && !s.rule_current);

    std::fs::create_dir_all(&k.dir).unwrap();
    std::fs::write(k.config_path(), serde_json::to_string(&config()).unwrap()).unwrap();
    k.apply(&mac()).unwrap();
    let s = k.status(true, &mac());
    assert!(s.rule_installed && s.rule_current);
    assert!(k.dir.join("assets/complex_modifications/keyknob.json").exists());
    let backup: Value = serde_json::from_str(&std::fs::read_to_string(k.dir.join("karabiner.json.keyknob-backup")).unwrap()).unwrap();
    assert_eq!(backup, config(), "backup is the file as it was before Keyknob touched it");

    // the saved changes moved on: Karabiner is out of date until applied again
    let mut newer = mac();
    newer.globe.push(GlobeKey::CapsLock);
    assert!(!k.status(true, &newer).rule_current);

    // nothing left to change: the rule goes away
    k.apply(&MacRemap::default()).unwrap();
    let mut after: Value = serde_json::from_str(&std::fs::read_to_string(k.config_path()).unwrap()).unwrap();
    // the Bluetooth "modify events" entry stays (harmless without rules); everything else is as before
    let devices = after["profiles"][1]["devices"].as_array_mut().unwrap();
    assert_eq!(devices.pop().unwrap()["identifiers"]["product_id"], 0xfa07);
    assert_eq!(after, config());
    assert!(!k.dir.join("assets/complex_modifications/keyknob.json").exists());
    assert!(k.status(true, &MacRemap::default()).rule_current, "no rule wanted, none there");
}

#[test]
fn apply_without_a_config_creates_one() {
    let h = home("fresh");
    let k = Karabiner::for_home(&h);
    k.apply(&mac()).unwrap();
    assert!(k.status(false, &mac()).rule_current);
}

#[test]
fn unreadable_config_is_left_alone_but_the_rule_file_is_offered() {
    let h = home("comments");
    let k = Karabiner::for_home(&h);
    std::fs::create_dir_all(&k.dir).unwrap();
    let text = "// my notes\n{ \"profiles\": [] }";
    std::fs::write(k.config_path(), text).unwrap();
    let e = k.apply(&mac()).unwrap_err();
    assert!(e.contains("Add predefined rule"), "{e}");
    assert_eq!(std::fs::read_to_string(k.config_path()).unwrap(), text);
    assert!(k.dir.join("assets/complex_modifications/keyknob.json").exists());
    assert!(k.status(true, &mac()).problem.is_some());
}

#[test]
fn bad_changes_are_refused_before_touching_files() {
    let h = home("bad");
    let k = Karabiner::for_home(&h);
    let mut r = mac();
    r.globe.push(GlobeKey::KnobPress);
    assert!(k.apply(&r).is_err());
    assert!(!k.dir.exists());
}

#[test]
fn bluetooth_f75_is_modified_unless_the_user_chose_otherwise() {
    let mut c = config();
    ensure_bluetooth_modified(&mut c).unwrap();
    let d = &c["profiles"][1]["devices"];
    assert_eq!(d.as_array().unwrap().len(), 2, "theirs kept, ours added");
    assert_eq!(d[1]["identifiers"], json!({ "is_keyboard": true, "is_pointing_device": true, "product_id": 0xfa07, "vendor_id": 0x3554 }));
    assert_eq!(d[1]["ignore"], false);
    ensure_bluetooth_modified(&mut c).unwrap();
    assert_eq!(c["profiles"][1]["devices"].as_array().unwrap().len(), 2, "added once");

    // the user turned it off themselves: leave it
    let mut c = config();
    c["profiles"][1]["devices"] = json!([{ "identifiers": { "is_keyboard": true, "is_pointing_device": true, "product_id": 0xfa07, "vendor_id": 0x3554 }, "ignore": true }]);
    ensure_bluetooth_modified(&mut c).unwrap();
    assert_eq!(c["profiles"][1]["devices"][0]["ignore"], true);
}
