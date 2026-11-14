use keyknob_core::action::Action;
use keyknob_core::catalog::catalog;
use std::collections::HashSet;

#[test]
fn every_spec_parses_and_round_trips() {
    for g in catalog() {
        assert!(!g.items.is_empty(), "{} is empty", g.name);
        for it in &g.items {
            let a = Action::parse(&it.spec).unwrap_or_else(|e| panic!("{}: {e}", it.spec));
            assert_eq!(Action::from_bytes(a.to_bytes()), a, "{}", it.spec);
            assert!(!it.label.is_empty());
        }
    }
}

#[test]
fn no_duplicate_specs() {
    let mut seen = HashSet::new();
    for g in catalog() {
        for it in g.items {
            let bytes = Action::parse(&it.spec).unwrap().to_bytes();
            assert!(seen.insert(bytes), "duplicate {}", it.spec);
        }
    }
}

#[test]
fn factory_reset_not_offered() {
    for g in catalog() {
        for it in g.items {
            assert_ne!(Action::parse(&it.spec).unwrap(), Action::Firmware(0x04), "{}", it.label);
        }
    }
}

#[test]
fn groups_in_order() {
    let names: Vec<&str> = catalog().iter().map(|g| g.name).collect();
    assert_eq!(
        names,
        [
            "Letters & numbers",
            "Function keys",
            "Editing & navigation",
            "Symbols",
            "Modifiers",
            "Media",
            "Mouse",
            "Keyboard functions",
            "Special"
        ]
    );
}

#[test]
fn labels_read_well() {
    let all: Vec<_> = catalog().into_iter().flat_map(|g| g.items).collect();
    let label = |spec: &str| all.iter().find(|i| i.spec == spec).unwrap().label.clone();
    assert_eq!(label("key:f13"), "F13");
    assert_eq!(label("consumer:0x00e9"), "Volume Up");
    assert_eq!(label("firmware:0x1a"), "macOS mode");
    assert_eq!(label("key:ctrl"), "Ctrl");
    assert_eq!(label("mouse:1"), "Mouse Left");
}

#[test]
fn items_carry_their_stored_bytes() {
    for g in catalog() {
        for it in g.items {
            assert_eq!(it.hex, hex::encode(Action::parse(&it.spec).unwrap().to_bytes()), "{}", it.spec);
        }
    }
}
