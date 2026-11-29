use keyknob_knob::action::KnobAction;
use keyknob_knob::rules::{load, KnobConfig, KnobEvent, Mods, Rule};

fn rule(mods: Mods, l: &str, r: &str, p: &str) -> Rule {
    Rule {
        app: "*".into(),
        mods,
        left: Some(KnobAction::parse(l).unwrap()),
        right: Some(KnobAction::parse(r).unwrap()),
        press: Some(KnobAction::parse(p).unwrap()),
    }
}
/// `""` = a blank cell (same as All apps).
fn app_rule(app: &str, mods: Mods, l: &str, r: &str, p: &str) -> Rule {
    let c = |s: &str| if s.is_empty() { None } else { Some(KnobAction::parse(s).unwrap()) };
    Rule { app: app.into(), mods, left: c(l), right: c(r), press: c(p) }
}
const CTRL: Mods = Mods { shift: false, ctrl: true, alt: false, win: false };
const SHIFT: Mods = Mods { shift: true, ctrl: false, alt: false, win: false };
const NONE: Mods = Mods { shift: false, ctrl: false, alt: false, win: false };

fn cfg() -> KnobConfig {
    KnobConfig {
        format: 1,
        enabled: true,
        rules: vec![rule(NONE, "scroll:up", "scroll:down", "media:play"), rule(SHIFT, "volume:-1", "volume:+1", "mute")],
    }
}

#[test]
fn resolve_matches_exact_mods() {
    let c = cfg();
    assert_eq!(c.resolve("", SHIFT, KnobEvent::Right), KnobAction::Volume(1));
    assert_eq!(c.resolve("", NONE, KnobEvent::Left), KnobAction::Scroll { dx: 0, dy: 1 });
}

#[test]
fn resolve_falls_back_to_no_mods_rule() {
    let ctrl = Mods { ctrl: true, ..NONE };
    assert_eq!(cfg().resolve("", ctrl, KnobEvent::Press), KnobAction::Media(keyknob_knob::action::MediaKey::PlayPause));
}

#[test]
fn empty_rules_mean_native() {
    let c = KnobConfig { rules: vec![], ..KnobConfig::default() };
    assert_eq!(c.resolve("", NONE, KnobEvent::Left), KnobAction::Native);
    assert_eq!(KnobConfig::default().resolve("", SHIFT, KnobEvent::Right), KnobAction::Native);
}

fn tmp(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("keyknob-rules-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d.join(name)
}

#[test]
fn load_missing_file_gives_defaults_quietly() {
    let (c, w) = load(&tmp("missing.json"));
    assert!(w.is_none());
    assert_eq!(c.rules.len(), 1);
    assert!(c.enabled);
}

#[test]
fn load_bad_files_gives_defaults_and_a_reason() {
    for (name, body, needle) in [
        ("empty.json", "", "knob.json"),
        ("fmt.json", r#"{"format":2,"enabled":true,"rules":[]}"#, "format 2"),
        ("act.json", r#"{"format":1,"enabled":true,"rules":[{"app":"*","mods":{},"left":"beep","right":"native","press":"native"}]}"#, "beep"),
    ] {
        let p = tmp(name);
        std::fs::write(&p, body).unwrap();
        let (c, w) = load(&p);
        let w = w.unwrap_or_else(|| panic!("{name}: no warning"));
        assert!(w.contains(needle), "{name}: {w}");
        assert_eq!(c.resolve("", NONE, KnobEvent::Left), KnobAction::Native);
    }
}

#[test]
fn save_and_load_round_trip() {
    let p = tmp("rt.json");
    cfg().save(&p).unwrap();
    let (c, w) = load(&p);
    assert!(w.is_none(), "{w:?}");
    assert_eq!(c.resolve("", SHIFT, KnobEvent::Left), KnobAction::Volume(-1));
    let text = std::fs::read_to_string(&p).unwrap();
    assert!(text.contains("\"scroll:up:1\""), "actions are stored as spec strings: {text}");
}

#[test]
fn per_app_lookup_order() {
    let c = KnobConfig {
        format: 1,
        enabled: true,
        rules: vec![
            rule(NONE, "native", "native", "mute"),
            rule(CTRL, "space:left", "space:right", "nothing"),
            app_rule("com.apple.Safari", NONE, "scroll:up", "scroll:down", ""),
            app_rule("com.apple.Safari", SHIFT, "zoom:out", "", ""),
        ],
    };
    let s = "com.apple.Safari";
    assert_eq!(c.resolve(s, NONE, KnobEvent::Left), KnobAction::Scroll { dx: 0, dy: 1 }); // 1
    assert_eq!(c.resolve(s, CTRL, KnobEvent::Right), KnobAction::Space { right: true }); // 2
    assert_eq!(c.resolve(s, SHIFT, KnobEvent::Left), KnobAction::Zoom(-1)); // 1
    assert_eq!(c.resolve(s, SHIFT, KnobEvent::Right), KnobAction::Scroll { dx: 0, dy: -1 }); // 3
    assert_eq!(c.resolve(s, NONE, KnobEvent::Press), KnobAction::Mute); // 4
    assert_eq!(c.resolve("com.other", NONE, KnobEvent::Left), KnobAction::Native);
    assert_eq!(c.resolve("", NONE, KnobEvent::Left), KnobAction::Native);
}

#[test]
fn old_files_still_load_and_blank_cells_are_omitted_when_saved() {
    let old = r#"{"format":1,"enabled":true,"rules":[{"app":"*","mods":{"shift":false,"ctrl":false,"alt":false,"win":false},"left":"scroll:up:1","right":"scroll:down:1","press":"media:play"}]}"#;
    let c: KnobConfig = serde_json::from_str(old).unwrap();
    assert_eq!(c.resolve("", NONE, KnobEvent::Left), KnobAction::Scroll { dx: 0, dy: 1 });
    let c2 = KnobConfig { rules: vec![app_rule("com.apple.Safari", NONE, "zoom:in", "", "")], ..c };
    let json = serde_json::to_string(&c2).unwrap();
    assert!(!json.contains("\"right\"") && !json.contains("\"press\""));
}
