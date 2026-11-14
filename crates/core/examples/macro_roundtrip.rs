//! Hardware check: write a test macro (assigned to no key), read it back, clear the bank.
//! `cargo run -p keyknob-core --example macro_roundtrip`
use keyknob_core::macros::{parse_bank, Macro};
use keyknob_core::session::{HidConnector, Session};
use keyknob_core::transport::RealSleep;

fn main() {
    let dir = dirs_dir();
    let mut s = Session::new(HidConnector, || RealSleep, dir);
    s.connect().expect("connect");
    let before = parse_bank(&s.macro_bank().expect("read"));
    println!("before: {} macros", before.len());
    let m = Macro::from_text("keyknob test", "hi", 10);
    s.save_macros(std::slice::from_ref(&m), &[]).expect("save (verified read-back)");
    let back = parse_bank(&s.macro_bank().expect("read"));
    println!("after save: {:?}", back.iter().map(|m| (&m.name, m.steps.len())).collect::<Vec<_>>());
    assert_eq!(back, vec![m]);
    s.save_macros(&before, &[]).expect("restore previous bank");
    let end = parse_bank(&s.macro_bank().expect("read"));
    println!("restored: {} macros", end.len());
    assert_eq!(end, before);
    println!("OK");
}

fn dirs_dir() -> std::path::PathBuf {
    std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_default().join(".local/share/keyknob")
}
