#[path = "support/mock.rs"]
mod mock;

use keyknob_core::action::Action;
use keyknob_core::backup::Backup;
use keyknob_core::session::{Connector, Session};
use keyknob_core::Error;
use mock::{MockTransport, NoSleep};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

fn factory(i: u8) -> Vec<u8> {
    let h = if i == 0 { include_str!("fixtures/f75pro-layer0.hex") } else { include_str!("fixtures/f75pro-layer1.hex") };
    hex::decode(h.trim()).unwrap()
}
fn empty_layer() -> Vec<u8> {
    let mut b = vec![0u8; 512];
    b[508..].copy_from_slice(&[0, 0, 0x5a, 0xa5]);
    b
}
fn led() -> Vec<u8> {
    let mut b = vec![0u8; 128];
    b[126] = 0x5a;
    b[127] = 0xa5;
    b
}
fn reply(cmd: u8, p: &[u8]) -> Vec<u8> {
    let mut r = vec![0u8; 520];
    r[0] = 6;
    r[1] = cmd;
    r[6..8].copy_from_slice(&(p.len() as u16).to_le_bytes());
    r[8..8 + p.len()].copy_from_slice(p);
    r
}
/// Replies for connect(): layers 0,1 then (if no backup yet) a full Backup::take.
fn connect_replies(with_backup: bool) -> Vec<Vec<u8>> {
    let mut v = vec![reply(0x83, &factory(0)), reply(0x83, &factory(1))];
    if with_backup {
        v.extend([
            reply(0x83, &factory(0)),
            reply(0x83, &factory(1)),
            reply(0x83, &empty_layer()),
            reply(0x83, &empty_layer()),
            reply(0x84, &led()),
        ]);
    }
    v
}

struct MockConnector(VecDeque<MockTransport>);
impl Connector<MockTransport> for MockConnector {
    fn connect(&mut self) -> Result<MockTransport, Error> {
        self.0.pop_front().ok_or(Error::NotConnected)
    }
}
fn transport(replies: Vec<Vec<u8>>) -> MockTransport {
    MockTransport { replies: replies.into(), ..Default::default() }
}
fn tmpdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("keyknob-session-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
type S = Session<MockTransport, NoSleep, MockConnector>;
fn session(ts: Vec<MockTransport>, dir: &Path) -> S {
    Session::new(MockConnector(ts.into()), NoSleep::default, dir.to_path_buf())
}
fn backups_in(dir: &Path) -> usize {
    std::fs::read_dir(dir).unwrap().filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().ends_with(".keyknob.json")).count()
}

#[test]
fn connect_reads_layers_and_makes_first_backup() {
    let dir = tmpdir("first");
    let mut s = session(vec![transport(connect_replies(true)), transport(connect_replies(false))], &dir);
    let first = s.connect().unwrap();
    assert!(first.is_some());
    assert!(s.is_connected());
    assert_eq!(s.layer(1).unwrap().get(78), Action::Consumer(0xe9));
    assert_eq!(backups_in(&dir), 1);
    assert_eq!(s.connect().unwrap(), None, "second connect must not write another backup");
    assert_eq!(backups_in(&dir), 1);
}

#[test]
fn set_key_writes_verified_and_updates_cache() {
    let dir = tmpdir("set");
    let mut after = factory(0);
    after[12..16].copy_from_slice(&[0, 0x01, 0, 0]); // slot 3 (Caps) -> Ctrl
    let mut r = connect_replies(true);
    r.extend([reply(0x83, &factory(0)), reply(0x83, &factory(0)), reply(0x83, &after)]);
    let mut s = session(vec![transport(r)], &dir);
    s.connect().unwrap();
    let a = s.set_key(0, 3, "key:ctrl", false).unwrap();
    assert_eq!(a.describe(), "Ctrl");
    assert_eq!(s.layer(0).unwrap().get(3).describe(), "Ctrl");
}

#[test]
fn set_key_refuses_last_fn_without_force() {
    let dir = tmpdir("fn");
    let mut r = connect_replies(true);
    r.push(reply(0x83, &factory(0))); // fresh read before editing
    let mut s = session(vec![transport(r)], &dir);
    s.connect().unwrap();
    assert!(matches!(s.set_key(0, 53, "disabled", false), Err(Error::WouldRemoveLastFn { layer: 0 })));
    assert_eq!(s.layer(0).unwrap().get(53), Action::Fn);
}

#[test]
fn set_key_with_force_removes_fn() {
    let dir = tmpdir("force");
    let mut after = factory(0);
    after[212..216].copy_from_slice(&[0, 0, 0, 0]);
    let mut r = connect_replies(true);
    r.extend([reply(0x83, &factory(0)), reply(0x83, &factory(0)), reply(0x83, &after)]);
    let mut s = session(vec![transport(r)], &dir);
    s.connect().unwrap();
    assert_eq!(s.set_key(0, 53, "disabled", true).unwrap(), Action::Disabled);
}

#[test]
fn session_reports_disconnect_and_reconnects() {
    let dir = tmpdir("disc");
    let mut dead = transport(connect_replies(true));
    let mut s = session(vec![], &dir);
    assert!(matches!(s.connect(), Err(Error::NotConnected)));
    assert!(!s.is_connected());
    assert!(matches!(s.set_key(0, 3, "key:ctrl", false), Err(Error::NotConnected)));

    dead.fail_sends = 0;
    let mut s = session(vec![dead, transport(connect_replies(false))], &dir);
    s.connect().unwrap();
    // board unplugged: the next read request fails at the HID layer
    // (queue empty => mock get_feature returns Hid error)
    assert!(matches!(s.set_key(0, 3, "key:ctrl", false), Err(Error::Hid(_))));
    assert!(!s.is_connected());
    s.connect().unwrap();
    assert!(s.is_connected());
}

#[test]
fn bad_spec_is_rejected_before_touching_the_board() {
    let dir = tmpdir("spec");
    let mut s = session(vec![transport(connect_replies(true))], &dir);
    s.connect().unwrap();
    assert!(matches!(s.set_key(0, 3, "key:nope", false), Err(Error::Parse(_))));
    assert!(s.is_connected());
}

#[test]
fn restore_refreshes_cache_and_factory_slot_reads_first_backup() {
    let dir = tmpdir("restore");
    let mut changed = factory(0);
    changed[12..16].copy_from_slice(&[0, 0x01, 0, 0]);
    let mut r = connect_replies(true);
    // restore of layers 0 and 1: read-before, write, read-back each; then cache refresh 0,1
    r.extend([
        reply(0x83, &changed), reply(0x83, &factory(0)),
        reply(0x83, &factory(1)), reply(0x83, &factory(1)),
        reply(0x83, &factory(0)), reply(0x83, &factory(1)),
    ]);
    let mut s = session(vec![transport(r)], &dir);
    let first = s.connect().unwrap().unwrap();
    let mut b = Backup::load(&first).unwrap();
    b.layers[2] = String::new();
    b.layers[3] = String::new();
    let p = dir.join("restore-me.json");
    b.save(&p).unwrap();
    s.restore_from(&p).unwrap();
    assert_eq!(s.layer(0).unwrap().get(3).describe(), "Caps Lock");
    assert_eq!(s.factory_slot(0, 3).unwrap().describe(), "Caps Lock");
    assert_eq!(s.factory_slot(1, 78).unwrap(), Action::Consumer(0xe9));
}
