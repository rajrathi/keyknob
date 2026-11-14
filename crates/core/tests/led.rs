use keyknob_core::led::*;

fn owners_block() -> Vec<u8> {
    hex::decode("0003030200000404070001200300000000000200020100ff020000000100030100000000000000000000000000000000000000000000000081ff03370937093709370937093709370937093709370037013700370937063700370007093709370937074707470744074407440744074407440744040804040404040404045aa5").unwrap()
}

#[test]
fn reads_the_owners_settings() {
    let b = LedBlock::parse(&owners_block()).unwrap();
    assert_eq!(b.effect(), 1);
    assert_eq!(b.effect_settings(1), Some(EffectSettings { brightness: 3, speed: 3, colour: 7 }));
    assert_eq!(b.sleep_seconds(), Some(60));
}

#[test]
fn setting_an_effect_and_its_look() {
    let mut b = LedBlock::parse(&owners_block()).unwrap();
    let before = b.as_bytes().to_vec();
    b.set_effect(3).unwrap();
    b.set_effect_settings(3, EffectSettings { brightness: 12, speed: 9, colour: 2 }).unwrap();
    assert_eq!(b.effect(), 3);
    assert_eq!(b.as_bytes()[0x09], 0);
    // slot 2 at 0x3e: brightness clamped to 9, speed to 4
    assert_eq!(&b.as_bytes()[0x3e..0x40], &[9, (4 << 4) | 2]);
    // nothing else moved
    let changed: Vec<usize> = (0..128).filter(|&i| b.as_bytes()[i] != before[i]).collect();
    assert_eq!(changed, vec![0x0a, 0x3f], "0x3e was already 9");
}

#[test]
fn self_define_effect_sets_its_flag_and_off_is_allowed() {
    let mut b = LedBlock::parse(&owners_block()).unwrap();
    b.set_effect(21).unwrap();
    assert_eq!((b.as_bytes()[0x09], b.effect()), (1, 21));
    b.set_effect(0).unwrap();
    assert_eq!((b.as_bytes()[0x09], b.effect()), (0, 0));
    assert!(b.set_effect(19).is_err());
    assert!(b.set_effect_settings(0, EffectSettings { brightness: 1, speed: 1, colour: 1 }).is_err());
}

#[test]
fn sleep_only_takes_known_values() {
    let mut b = LedBlock::parse(&owners_block()).unwrap();
    b.set_sleep_seconds(None).unwrap();
    assert_eq!((b.as_bytes()[0x18], b.sleep_seconds()), (0, None));
    b.set_sleep_seconds(Some(600)).unwrap();
    assert_eq!(b.as_bytes()[0x18], 20);
    assert!(b.set_sleep_seconds(Some(61)).is_err());
    assert_eq!(SLEEP_CHOICES, [60, 90, 120, 180, 240, 300, 600, 900, 1200]);
}

#[test]
fn effects_table() {
    let e = effects();
    assert_eq!(e.len(), 20);
    assert_eq!(e[0], (0, "Off"));
    assert!(e.contains(&(1, "Fixed on")) && e.contains(&(18, "Rotating storm")) && e.contains(&(21, "Per-key colours")));
}
