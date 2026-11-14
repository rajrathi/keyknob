use keyknob_core::action::*;

#[test]
fn known_codes() {
    assert_eq!(Action::from_bytes([0, 0, 0, 0x29]), Action::Key { mods: Mods(0), usage: 0x29 });
    assert_eq!(Action::from_bytes([2, 0, 0, 0xcd]), Action::Consumer(0xcd));
    assert_eq!(Action::from_bytes([0x0d, 0, 0, 0]), Action::Fn);
    assert_eq!(Action::from_bytes([3, 1, 1, 0]), Action::Macro { mode: 1, count: 1, index: 0 });
    assert_eq!(Action::from_bytes([0, 0, 0, 0]), Action::Disabled);
}

#[test]
fn round_trip_is_byte_exact() {
    for b in [
        [0x0d, 1, 0, 0],
        [5, 1, 0, 7],
        [0x42, 9, 9, 9],
        [7, 1, 0, 0x1a],
        [0, 0x22, 0, 0x2b],
        [0, 0, 0x5a, 0xa5],
        [1, 3, 0, 0],
        [8, 1, 2, 3],
    ] {
        assert_eq!(Action::from_bytes(b).to_bytes(), b, "{b:02x?}");
    }
}

#[test]
fn round_trip_exhaustive_over_structured_space() {
    // every type byte × a spread of other bytes
    for t in 0..=255u8 {
        for x in [0u8, 1, 0x29, 0x80, 0xff] {
            for y in [0u8, 2, 0xff] {
                for z in [0u8, 0x29, 0xe9, 0xff] {
                    let b = [t, x, y, z];
                    assert_eq!(Action::from_bytes(b).to_bytes(), b, "{b:02x?}");
                }
            }
        }
    }
}

#[test]
fn parse_specs() {
    assert_eq!(Action::parse("key:f14").unwrap().to_bytes(), [0, 0, 0, 0x69]);
    assert_eq!(Action::parse("key:ctrl+shift+tab").unwrap().to_bytes(), [0, 0x03, 0, 0x2b]);
    assert_eq!(Action::parse("KEY:0x29").unwrap().to_bytes(), [0, 0, 0, 0x29]);
    assert_eq!(Action::parse("consumer:0x00e9").unwrap().to_bytes(), [2, 0, 0, 0xe9]);
    assert_eq!(Action::parse("mouse:2").unwrap().to_bytes(), [5, 2, 0, 0]);
    assert_eq!(Action::parse("firmware:0x1a").unwrap().to_bytes(), [7, 0, 0, 0x1a]);
    assert_eq!(Action::parse("raw:0d000000").unwrap(), Action::Fn);
    assert_eq!(Action::parse("disabled").unwrap(), Action::Disabled);
    assert_eq!(Action::parse("fn").unwrap(), Action::Fn);
    assert!(Action::parse("key:nope").is_err());
    assert!(Action::parse("raw:0d00").is_err());
    assert!(Action::parse("mouse:3").is_err());
}

#[test]
fn describe_reads_well() {
    assert_eq!(Action::parse("key:ctrl+shift+tab").unwrap().describe(), "Ctrl+Shift+Tab");
    assert_eq!(Action::Consumer(0xe9).describe(), "Volume Up");
    assert_eq!(Action::Consumer(0x0123).describe(), "Consumer 0x0123");
    assert_eq!(Action::from_bytes([0x0d, 1, 0, 0]).describe(), "raw 0d010000");
    assert_eq!(Action::Key { mods: Mods(0), usage: 0x29 }.describe(), "Esc");
}

#[test]
fn usage_names_round_trip() {
    for u in (0x04..=0x27).chain(0x3a..=0x45).chain(0x68..=0x73).chain(0xe0..=0xe7) {
        let n = usage_name(u).unwrap_or_else(|| panic!("no name for {u:#x}"));
        assert_eq!(usage_from_name(n), Some(u));
    }
    assert_eq!(usage_from_name("f13"), Some(0x68));
    assert_eq!(usage_from_name("a"), Some(0x04));
}

#[test]
fn macro_specs() {
    assert_eq!(Action::parse("macro:1").unwrap().to_bytes(), [3, 1, 1, 0]);
    assert_eq!(Action::parse("macro:3:held").unwrap().to_bytes(), [3, 2, 1, 2]);
    assert_eq!(Action::parse("macro:2:toggle").unwrap().to_bytes(), [3, 4, 1, 1]);
    assert_eq!(Action::parse("macro:1:once:5").unwrap().to_bytes(), [3, 1, 5, 0]);
    assert_eq!(Action::parse("macro:3:held").unwrap().describe(), "Macro 3 (repeat while held)");
    for bad in ["macro:0", "macro:x", "macro:1:sometimes", "macro:1:once:0", "macro:300"] {
        assert!(Action::parse(bad).is_err(), "{bad}");
    }
}
