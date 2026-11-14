#[path = "support/mock.rs"]
mod mock;

use keyknob_core::backup::Backup;
use keyknob_core::keyboard::Keyboard;
use keyknob_core::layer::END_MARKER;
use mock::{MockTransport, NoSleep};

fn layer_bytes(tag: u8) -> Vec<u8> {
    let mut b = vec![0u8; 512];
    b[0..4].copy_from_slice(&[0, 0, 0, 0x29]);
    b[8..12].copy_from_slice(&[0, 0, 0, tag]);
    b[508..512].copy_from_slice(&END_MARKER);
    b
}
fn led_bytes() -> Vec<u8> {
    let mut b = vec![0u8; 128];
    b[126] = 0x5a;
    b[127] = 0xa5;
    b[0x18] = 2;
    b
}
fn reply(cmd: u8, payload: &[u8]) -> Vec<u8> {
    let mut r = vec![0u8; 520];
    r[0] = 0x06;
    r[1] = cmd;
    r[6..8].copy_from_slice(&(payload.len() as u16).to_le_bytes());
    r[8..8 + payload.len()].copy_from_slice(payload);
    r
}
fn kb_with(replies: Vec<Vec<u8>>) -> Keyboard<MockTransport, NoSleep> {
    Keyboard::new(MockTransport { replies: replies.into(), ..Default::default() }, NoSleep::default())
}
fn full_board() -> Vec<Vec<u8>> {
    vec![
        reply(0x83, &layer_bytes(4)),
        reply(0x83, &layer_bytes(5)),
        reply(0x83, &layer_bytes(6)),
        reply(0x83, &layer_bytes(7)),
        reply(0x84, &led_bytes()),
    ]
}
fn tmp(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("keyknob-test-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d.join(name)
}

#[test]
fn take_save_load_round_trip() {
    let mut kb = kb_with(full_board());
    let b = Backup::take(&mut kb).unwrap();
    assert_eq!(b.format, 1);
    assert_eq!(b.layers.len(), 4);
    assert_eq!(hex::decode(&b.layers[2]).unwrap(), layer_bytes(6));
    assert_eq!(hex::decode(&b.led).unwrap(), led_bytes());
    let p = tmp("rt.keyknob.json");
    b.save(&p).unwrap();
    let l = Backup::load(&p).unwrap();
    assert_eq!(l.layers, b.layers);
    assert_eq!(l.led, b.led);
    assert_eq!(l.created, b.created);
}

#[test]
fn unreadable_upper_layer_is_kept_empty_but_layer0_is_required() {
    let mut r = full_board();
    r[3] = reply(0x83, &[0u8; 512]); // layer 3: no end marker
    let b = Backup::take(&mut kb_with(r)).unwrap();
    assert_eq!(b.layers[3], "");
    let mut r = full_board();
    r[0] = reply(0x83, &[0u8; 512]);
    assert!(Backup::take(&mut kb_with(r)).is_err());
}

#[test]
fn load_rejects_bad_files() {
    let p = tmp("bad.keyknob.json");
    std::fs::write(&p, r#"{"format":2,"created":"x","layers":["","","",""],"led":""}"#).unwrap();
    assert!(Backup::load(&p).is_err());
    std::fs::write(&p, r#"{"format":1,"created":"x","layers":["00ff","","",""],"led":""}"#).unwrap();
    assert!(Backup::load(&p).is_err());
    std::fs::write(&p, "not json").unwrap();
    assert!(Backup::load(&p).is_err());
    assert!(Backup::load(&tmp("missing.json")).is_err());
}

#[test]
fn restore_writes_each_nonempty_layer_verified() {
    let mut b = Backup::take(&mut kb_with(full_board())).unwrap();
    b.layers[3] = String::new();
    // per layer: read-before, read-back (== backup)
    let mut replies = vec![];
    for tag in [4u8, 5, 6] {
        replies.push(reply(0x83, &layer_bytes(tag + 10)));
        replies.push(reply(0x83, &layer_bytes(tag)));
    }
    let mut kb = kb_with(replies);
    b.restore(&mut kb).unwrap();
    let writes: Vec<_> = kb.t().sent.iter().filter(|p| p[1] == 0x03).collect();
    assert_eq!(writes.len(), 3);
    assert_eq!(writes[1][2], 1); // sub = layer 1
    assert_eq!(&writes[1][8..520], &layer_bytes(5)[..]);
}
