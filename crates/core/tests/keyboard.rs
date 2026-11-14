#[path = "support/mock.rs"]
mod mock;

use keyknob_core::action::Action;
use keyknob_core::keyboard::Keyboard;
use keyknob_core::layer::{Layer, END_MARKER};
use keyknob_core::Error;
use mock::{MockTransport, NoSleep};

fn base() -> Vec<u8> {
    let mut b = vec![0u8; 512];
    b[0..4].copy_from_slice(&[0, 0, 0, 0x29]);
    b[400..404].copy_from_slice(&[0x0d, 0, 0, 0]);
    b[480..484].copy_from_slice(&[2, 0, 0, 0xe9]);
    b[508..512].copy_from_slice(&END_MARKER);
    b
}

fn reply(cmd: u8, payload: &[u8]) -> Vec<u8> {
    let mut r = vec![0u8; 520];
    r[0] = 0x06;
    r[1] = cmd;
    r[4] = 1;
    r[6..8].copy_from_slice(&(payload.len() as u16).to_le_bytes());
    r[8..8 + payload.len()].copy_from_slice(payload);
    r
}

fn kb_with(replies: Vec<Vec<u8>>) -> Keyboard<MockTransport, NoSleep> {
    let t = MockTransport { replies: replies.into(), ..Default::default() };
    Keyboard::new(t, NoSleep::default())
}

#[test]
fn read_layer_sends_request_and_parses() {
    let mut kb = kb_with(vec![reply(0x83, &base())]);
    let l = kb.read_layer(0).unwrap();
    assert_eq!(&kb.t().sent[0][..8], &[0x06, 0x83, 0x00, 0, 1, 0, 0x00, 0x02]);
    assert_eq!(kb.t().sent[0].len(), 520);
    assert_eq!(l.get(0).to_bytes(), [0, 0, 0, 0x29]);
    assert_eq!(kb.s().total_ms.get(), 20);
}

#[test]
fn read_layer_out_of_range() {
    let mut kb = kb_with(vec![]);
    assert!(matches!(kb.read_layer(4), Err(Error::BadLayer(_))));
    assert!(kb.t().sent.is_empty());
}

#[test]
fn read_led_block() {
    let mut led = [0u8; 128];
    led[126] = 0x5a;
    led[127] = 0xa5;
    led[0x0a] = 7;
    let mut kb = kb_with(vec![reply(0x84, &led)]);
    assert_eq!(kb.read_led().unwrap().effect(), 7);
    assert_eq!(&kb.t().sent[0][..8], &[0x06, 0x84, 0, 0, 1, 0, 0x80, 0]);
}

#[test]
fn garbled_reply_means_no_write() {
    let mut kb = kb_with(vec![reply(0x84, &base())]);
    let mut l = Layer::parse(0, &base()).unwrap();
    l.set(120, Action::Disabled, false).unwrap();
    assert!(kb.write_layer_verified(&l).is_err());
    assert_eq!(kb.t().sent.len(), 1); // only the read request
}

#[test]
fn verified_write_happy_path() {
    let mut l = Layer::parse(0, &base()).unwrap();
    l.set(120, Action::parse("key:f14").unwrap(), false).unwrap();
    let mut kb = kb_with(vec![reply(0x83, &base()), reply(0x83, l.as_bytes())]);
    kb.write_layer_verified(&l).unwrap();
    let w = &kb.t().sent[1];
    assert_eq!(&w[..8], &[6, 3, 0, 0, 1, 0, 0, 2]);
    assert_eq!(&w[8 + 480..8 + 484], &[0, 0, 0, 0x69]);
    assert_eq!(kb.t().sent.len(), 3);
}

#[test]
fn readback_mismatch_restores() {
    let mut l = Layer::parse(0, &base()).unwrap();
    l.set(120, Action::Disabled, false).unwrap();
    let mut kb = kb_with(vec![reply(0x83, &base()), reply(0x83, &base()), reply(0x83, &base())]);
    let e = kb.write_layer_verified(&l).unwrap_err();
    assert!(matches!(e, Error::VerifyFailed { layer: 0, restored: true }));
    assert_eq!(&kb.t().sent[3][8..8 + 512], &base()[..]); // the restore write
}

#[test]
fn readback_mismatch_restore_also_fails() {
    let mut l = Layer::parse(0, &base()).unwrap();
    l.set(120, Action::Disabled, false).unwrap();
    let mut other = base();
    other[4..8].copy_from_slice(&[0, 0, 0, 0x1e]);
    let mut kb = kb_with(vec![reply(0x83, &base()), reply(0x83, &other), reply(0x83, &other)]);
    let e = kb.write_layer_verified(&l).unwrap_err();
    assert!(matches!(e, Error::VerifyFailed { layer: 0, restored: false }));
}

#[test]
fn write_retries_three_times() {
    let mut kb = kb_with(vec![]);
    kb.t_mut().fail_sends = 2;
    kb.write(0x03, 0, &[1; 512]).unwrap();
    assert_eq!(kb.t().send_attempts, 3);
    kb.t_mut().fail_sends = 3;
    assert!(kb.write(0x03, 0, &[1; 512]).is_err());
    assert_eq!(kb.t().send_attempts, 6);
}

#[test]
fn probe_reads_layer_without_sanity_check() {
    let mut odd = base();
    odd[0..4].copy_from_slice(&[0, 0, 0, 0x35]); // slot 0 = grave, not Esc
    let mut kb = kb_with(vec![reply(0x83, &odd), reply(0x83, &odd)]);
    assert!(kb.read_layer(0).is_err());
    assert_eq!(kb.read_layer_raw(0).unwrap().get(0).to_bytes(), [0, 0, 0, 0x35]);
}

#[test]
fn raw_reply_is_returned_undecoded_for_diagnostics() {
    let mut kb = kb_with(vec![reply(0x84, &[9, 9])]);
    let r = kb.read_reply_raw(0x03, 1, 512).unwrap();
    assert_eq!(r.len(), 520);
    assert_eq!(&r[..2], &[0x06, 0x84]);
    assert_eq!(&kb.t().sent[0][..3], &[0x06, 0x83, 0x01]);
}
