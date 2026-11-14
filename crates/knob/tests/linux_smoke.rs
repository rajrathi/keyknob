//! Needs the real keyboard plugged in and the udev rule installed:
//! `cargo test -p keyknob-knob --test linux_smoke -- --ignored`
#![cfg(target_os = "linux")]

use keyknob_knob::linux::{spawn, UinputOutput};
use keyknob_knob::rules::KnobConfig;
use std::sync::{Arc, RwLock};

#[test]
#[ignore]
fn virtual_devices_can_be_created() {
    UinputOutput::new().expect("uinput");
}

#[test]
#[ignore]
fn attaches_to_the_real_keyboard_with_passthrough_defaults() {
    let h = spawn(Arc::new(RwLock::new(KnobConfig::default())));
    std::thread::sleep(std::time::Duration::from_secs(3));
    let s = h.status();
    eprintln!("{s:#?}");
    assert!(s.error.is_none(), "{:?}", s.error);
    assert!(s.attached.iter().any(|n| n.contains("Consumer Control") && n.contains("knob turns")), "{:?}", s.attached);
    assert!(s.attached.iter().any(|n| n.contains("knob press")), "{:?}", s.attached);
}
