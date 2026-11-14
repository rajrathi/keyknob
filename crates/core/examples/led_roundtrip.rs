//! Hardware check: write the lighting block back unchanged (verified), no visible change.
//! `cargo run -p keyknob-core --example led_roundtrip`
use keyknob_core::session::{HidConnector, Session};
use keyknob_core::transport::RealSleep;

fn main() {
    let dir = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_default().join(".local/share/keyknob");
    let mut s = Session::new(HidConnector, || RealSleep, dir);
    s.connect().expect("connect");
    let b = s.read_led().expect("read");
    println!("effect {} settings {:?} sleep {:?}", b.effect(), b.effect_settings(b.effect()), b.sleep_seconds());
    s.write_led(&b).expect("write unchanged (verified)");
    println!("OK");
}
