use keyknob_core::action::Action;
use keyknob_core::layer::*;
use keyknob_core::led::LedBlock;
use keyknob_core::Error;

fn base() -> Vec<u8> {
    let mut b = vec![0u8; 512];
    b[0..4].copy_from_slice(&[0, 0, 0, 0x29]);
    b[400..404].copy_from_slice(&[0x0d, 0, 0, 0]); // slot 100 = Fn
    b[480..484].copy_from_slice(&[2, 0, 0, 0xe9]); // slot 120 = Volume Up
    b[508..512].copy_from_slice(&END_MARKER);
    b
}

#[test]
fn parses_and_validates() {
    let l = Layer::parse(0, &base()).unwrap();
    l.check_sane().unwrap();
    let mut bad = base();
    bad[511] = 0;
    assert!(matches!(Layer::parse(0, &bad), Err(Error::BadLayer(_))));
    assert!(Layer::parse(0, &base()[..511]).is_err());
    let mut noesc = base();
    noesc[3] = 0x04;
    assert!(Layer::parse(0, &noesc).unwrap().check_sane().is_err());
    assert!(Layer::parse(1, &noesc).unwrap().check_sane().is_ok());
}

#[test]
fn set_and_find() {
    let mut l = Layer::parse(0, &base()).unwrap();
    assert_eq!(l.find(|a| *a == Action::Consumer(0xe9)), vec![120]);
    l.set(120, Action::parse("key:f14").unwrap(), false).unwrap();
    assert_eq!(&l.as_bytes()[480..484], &[0, 0, 0, 0x69]);
    assert_eq!(l.get(120), Action::parse("key:f14").unwrap());
    assert!(matches!(l.set(127, Action::Disabled, false), Err(Error::ReservedSlot)));
    assert!(matches!(l.set(500, Action::Disabled, false), Err(Error::ReservedSlot)));
}

#[test]
fn guards_last_fn() {
    let mut l = Layer::parse(0, &base()).unwrap();
    assert!(matches!(l.set(100, Action::Disabled, false), Err(Error::WouldRemoveLastFn { layer: 0 })));
    assert_eq!(l.get(100), Action::Fn, "refused set must not change the slot");
    l.set(5, Action::Fn, false).unwrap();
    l.set(100, Action::Disabled, false).unwrap(); // another Fn exists now
    let mut m = Layer::parse(0, &base()).unwrap();
    m.set(100, Action::Disabled, true).unwrap();
    m.set(100, Action::Fn, false).unwrap(); // Fn → Fn is fine
}

#[test]
fn layer_without_fn_can_be_edited() {
    let mut b = base();
    b[400..404].copy_from_slice(&[0, 0, 0, 0]);
    let mut l = Layer::parse(1, &b).unwrap();
    l.set(3, Action::Disabled, false).unwrap();
}

#[test]
fn led_block() {
    let mut b = [0u8; 128];
    b[126] = 0x5a;
    b[127] = 0xa5;
    b[0x0a] = 3;
    b[0x18] = 2;
    b[0x1a] = 1;
    let l = LedBlock::parse(&b).unwrap();
    assert_eq!((l.effect(), l.sleep_code(), l.firmware_mode_flag()), (3, 2, 1));
    assert_eq!(l.as_bytes(), &b);
    b[127] = 0;
    assert!(matches!(LedBlock::parse(&b), Err(Error::BadLedBlock)));
    assert!(LedBlock::parse(&[0u8; 64]).is_err());
}
