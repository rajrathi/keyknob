#[path = "support/mock.rs"]
mod mock;

use keyknob_core::api;
use keyknob_core::session::{Connector, Session};
use keyknob_core::Error;
use mock::{MockTransport, NoSleep};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

fn factory(i: u8) -> Vec<u8> {
    let h = if i == 0 { include_str!("fixtures/f75pro-layer0.hex") } else { include_str!("fixtures/f75pro-layer1.hex") };
    hex::decode(h.trim()).unwrap()
}
fn reply(cmd: u8, p: &[u8]) -> Vec<u8> {
    let mut r = vec![0u8; 520];
    r[0] = 6;
    r[1] = cmd;
    r[6..8].copy_from_slice(&(p.len() as u16).to_le_bytes());
    r[8..8 + p.len()].copy_from_slice(p);
    r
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
fn connect_replies() -> Vec<Vec<u8>> {
    vec![
        reply(0x83, &factory(0)), reply(0x83, &factory(1)),
        reply(0x83, &factory(0)), reply(0x83, &factory(1)), reply(0x83, &empty_layer()), reply(0x83, &empty_layer()),
        reply(0x84, &led()),
    ]
}
struct MockConnector(VecDeque<MockTransport>);
impl Connector<MockTransport> for MockConnector {
    fn connect(&mut self) -> Result<MockTransport, Error> {
        self.0.pop_front().ok_or(Error::NotConnected)
    }
}
fn tmpdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("keyknob-api-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
type S = Session<MockTransport, NoSleep, MockConnector>;
fn connected(extra: Vec<Vec<u8>>, name: &str) -> S {
    let mut r = connect_replies();
    r.extend(extra);
    let t = MockTransport { replies: r.into(), ..Default::default() };
    let mut s = Session::new(MockConnector(vec![t].into()), NoSleep::default, tmpdir(name));
    assert!(api::connect(&mut s).connected);
    s
}

#[test]
fn connect_reports_errors_as_status() {
    let mut s: S = Session::new(MockConnector(VecDeque::new()), NoSleep::default, tmpdir("nc"));
    let st = api::connect(&mut s);
    assert!(!st.connected);
    assert!(st.message.unwrap().contains("USB-C cable"));
    let json = serde_json::to_string(&api::connect(&mut s)).unwrap();
    assert!(json.contains("\"backupPath\""), "{json}");
}

#[test]
fn get_layer_returns_127_slots_with_labels() {
    let s = connected(vec![], "layer");
    let l = api::get_layer(&s, 1).unwrap();
    assert_eq!(l.len(), 127);
    assert_eq!(l[78].hex, "020000e9");
    assert_eq!(l[78].label, "Volume Up");
    assert!(api::get_layer(&s, 2).is_err());
    let f = api::get_factory_layer(&s, 0).unwrap();
    assert_eq!(f[0].label, "Esc");
}

#[test]
fn layout_dto_has_the_knob() {
    let k = api::get_layout();
    assert_eq!(k.len(), 81);
    assert!(k.iter().any(|k| k.slot == 84 && k.label == "Knob"));
    let json = serde_json::to_string(&k[0]).unwrap();
    assert_eq!(json, r#"{"slot":0,"label":"Esc","x":0.0,"y":0.0,"w":1.0}"#);
}

#[test]
fn set_key_maps_last_fn_to_needs_force() {
    let mut s = connected(vec![reply(0x83, &factory(0))], "force");
    let e = api::set_key(&mut s, 0, 53, "disabled", false).unwrap_err();
    assert!(e.starts_with(api::NEEDS_FORCE), "{e}");
    assert!(e.contains("Fn"));
}

#[test]
fn set_key_calls_are_serialized() {
    let mut caps_ctrl = factory(0);
    caps_ctrl[12..16].copy_from_slice(&[0, 1, 0, 0]);
    let mut both = caps_ctrl.clone();
    both[4..8].copy_from_slice(&[0, 0, 0, 0x29]); // slot 1 (`) -> Esc
    let s = connected(
        vec![
            reply(0x83, &factory(0)), reply(0x83, &factory(0)), reply(0x83, &caps_ctrl),
            reply(0x83, &caps_ctrl), reply(0x83, &caps_ctrl), reply(0x83, &both),
        ],
        "serial",
    );
    let shared = Arc::new(Mutex::new(s));
    let a = {
        let sh = shared.clone();
        std::thread::spawn(move || api::set_key(&mut sh.lock().unwrap(), 0, 3, "key:ctrl", false))
    };
    a.join().unwrap().unwrap();
    let b = {
        let sh = shared.clone();
        std::thread::spawn(move || api::set_key(&mut sh.lock().unwrap(), 0, 1, "key:esc", false))
    };
    b.join().unwrap().unwrap();
    let s = shared.lock().unwrap();
    let l = api::get_layer(&s, 0).unwrap();
    assert_eq!(l[3].label, "Ctrl");
    assert_eq!(l[1].label, "Esc");
}

#[test]
fn poll_notices_unplug_and_reconnects_when_back() {
    let mut s = connected(vec![], "poll");
    assert!(api::poll(&mut s).connected, "still plugged in");
    // pull the cable
    s.transport_mut().unwrap().gone = true;
    let st = api::poll(&mut s);
    assert!(!st.connected);
    assert!(st.message.unwrap().contains("USB-C cable"));
    assert!(api::get_layer(&s, 0).is_err(), "no stale layers after unplug");
    // still unplugged: connector has nothing to hand out
    assert!(!api::poll(&mut s).connected);
}

#[test]
fn poll_reconnects_when_the_board_comes_back() {
    let dir = tmpdir("back");
    let t1 = MockTransport { replies: connect_replies().into(), ..Default::default() };
    let t2 = MockTransport { replies: vec![reply(0x83, &factory(0)), reply(0x83, &factory(1))].into(), ..Default::default() };
    let mut s: S = Session::new(MockConnector(vec![t1, t2].into()), NoSleep::default, dir);
    assert!(api::connect(&mut s).connected);
    s.transport_mut().unwrap().gone = true;
    assert!(!api::poll(&mut s).connected);
    let st = api::poll(&mut s);
    assert!(st.connected, "{:?}", st.message);
    assert_eq!(api::get_layer(&s, 1).unwrap()[78].label, "Volume Up");
}

#[test]
fn knob_press_setup_and_plain() {
    let mut f15 = factory(0);
    f15[336..340].copy_from_slice(&[0, 0, 0, 0x6a]);
    let mut s = connected(
        vec![
            reply(0x83, &factory(0)), reply(0x83, &factory(0)), reply(0x83, &f15),
            reply(0x83, &f15), reply(0x83, &f15), reply(0x83, &factory(0)),
        ],
        "knobpress",
    );
    assert_eq!(api::knob_press_state(&s), Some("plain"));
    assert_eq!(api::knob_press_setup(&mut s).unwrap().hex, "0000006a");
    assert_eq!(api::knob_press_state(&s), Some("f15"));
    assert_eq!(api::knob_press_plain(&mut s).unwrap().hex, "0700001d");
    assert_eq!(api::knob_press_state(&s), Some("plain"));
}

#[test]
fn knob_press_state_unknown_when_disconnected() {
    let s: S = Session::new(MockConnector(VecDeque::new()), NoSleep::default, tmpdir("kps"));
    assert_eq!(api::knob_press_state(&s), None);
}

fn bank_replies(bank: &[u8]) -> Vec<Vec<u8>> {
    // read_long of `bank.len()` bytes, ≤512 per packet
    bank.chunks(512).map(|c| reply(0x85, c)).collect()
}

#[test]
fn get_macros_reads_the_bank() {
    use keyknob_core::macros::{encode_bank, Macro, MAX_BANK};
    let mut bank = encode_bank(&[Macro::from_text("hi", "hi", 10)]).unwrap();
    bank.resize(MAX_BANK, 0);
    let mut s = connected(bank_replies(&bank), "getmacros");
    let m = api::get_macros(&mut s).unwrap();
    assert_eq!(m.macros.len(), 1);
    assert_eq!(m.macros[0].name, "hi");
    assert_eq!(m.capacity, MAX_BANK);
    assert_eq!(m.bytes_used, 4 + 1 + 4 + 4 * 4);
}

#[test]
fn save_macros_writes_then_verifies() {
    use keyknob_core::macros::{encode_bank, Macro};
    let ms = vec![Macro::from_text("a", "a", 5)];
    let bank = encode_bank(&ms).unwrap();
    let mut s = connected(bank_replies(&bank), "savemacros");
    api::save_macros(&mut s, ms, vec![]).unwrap();
    let t = s.transport_mut().unwrap();
    let w = t.sent.iter().find(|p| p[1] == 0x05).expect("a macro write");
    assert_eq!(u16::from_le_bytes([w[6], w[7]]) as usize, bank.len());
    assert_eq!(&w[8..8 + bank.len()], &bank[..]);
}

#[test]
fn save_macros_fails_when_read_back_differs() {
    use keyknob_core::macros::Macro;
    let mut s = connected(bank_replies(&[0u8; 21]), "savemacrosbad");
    let e = api::save_macros(&mut s, vec![Macro::from_text("a", "a", 5)], vec![]).unwrap_err();
    assert!(e.contains("macro"), "{e}");
}

#[test]
fn deleting_a_macro_repoints_keys() {
    use keyknob_core::macros::{encode_bank, Macro};
    // Base layer: slot 3 → macro index 1, slot 9 → macro index 0
    let mut l0 = factory(0);
    l0[12..16].copy_from_slice(&[3, 1, 1, 1]);
    l0[36..40].copy_from_slice(&[3, 2, 1, 0]);
    let mut after = l0.clone();
    after[12..16].copy_from_slice(&[3, 1, 1, 0]); // index 1 → 0
    after[36..40].copy_from_slice(&[0, 0, 0, 0]); // deleted → Disabled
    let kept = vec![Macro::from_text("b", "b", 5)];
    let bank = encode_bank(&kept).unwrap();
    let mut extra = vec![
        // layer 0: read for edit, read-before (verify), read-back
        reply(0x83, &l0), reply(0x83, &l0), reply(0x83, &after),
        // layer 1: read for edit (no macro keys → no write)
        reply(0x83, &factory(1)),
    ];
    extra.extend(bank_replies(&bank));
    let mut s = connected(extra, "remap");
    api::save_macros(&mut s, kept, vec![None, Some(0)]).unwrap();
    let l = api::get_layer(&s, 0).unwrap();
    assert_eq!(l[3].hex, "03010100");
    assert_eq!(l[9].hex, "00000000");
}

fn led_with(effect: u8) -> Vec<u8> {
    let mut b = led();
    b[0x0a] = effect;
    b[0x18] = 2;
    b[0x3a] = 3;
    b[0x3b] = 0x37;
    b
}

#[test]
fn get_lighting_reports_effect_look_and_sleep() {
    let mut s = connected(vec![reply(0x84, &led_with(1))], "getled");
    let l = api::get_lighting(&mut s).unwrap();
    assert_eq!(l.effect, 1);
    assert_eq!(l.settings.unwrap().brightness, 3);
    assert_eq!(l.sleep_seconds, Some(60));
    assert_eq!(l.effects.len(), 20);
}

#[test]
fn set_lighting_is_read_modify_write_and_verified() {
    let mut want = led_with(1);
    want[0x0a] = 3;
    want[0x3e] = 5;
    want[0x3f] = (2 << 4) | 1;
    want[0x18] = 0;
    // read (modify), read-before (verify), read-back
    let mut s = connected(vec![reply(0x84, &led_with(1)), reply(0x84, &led_with(1)), reply(0x84, &want)], "setled");
    let req = api::LightingChange {
        effect: 3,
        settings: Some(keyknob_core::led::EffectSettings { brightness: 5, speed: 2, colour: 1 }),
        sleep_seconds: None,
    };
    let got = api::set_lighting(&mut s, req).unwrap();
    assert_eq!(got.effect, 3);
    let w = s.transport_mut().unwrap().sent.iter().find(|p| p[1] == 0x04).cloned().expect("LED write");
    assert_eq!(&w[8..136], &want[..]);
}

#[test]
fn set_lighting_restores_when_read_back_differs() {
    let mut s = connected(vec![reply(0x84, &led_with(1)), reply(0x84, &led_with(1)), reply(0x84, &led_with(1)), reply(0x84, &led_with(1))], "setledbad");
    let req = api::LightingChange { effect: 2, settings: None, sleep_seconds: Some(60) };
    let e = api::set_lighting(&mut s, req).unwrap_err();
    assert!(e.contains("lighting"), "{e}");
}

#[test]
fn globe_setup_on_caps_and_undo() {
    let (f0, f1) = (factory(0), factory(1));
    let (mut g0, mut g1) = (f0.clone(), f1.clone());
    g0[12..16].copy_from_slice(&[0, 0, 0, 0x6b]);
    g1[12..16].copy_from_slice(&[0, 0, 0, 0x6b]);
    let mut s = connected(
        vec![
            // setup: L0 slot 3, then L1 slot 3 (read, re-read, read back)
            reply(0x83, &f0), reply(0x83, &f0), reply(0x83, &g0),
            reply(0x83, &f1), reply(0x83, &f1), reply(0x83, &g1),
            // undo: the same two slots, back to factory
            reply(0x83, &g0), reply(0x83, &g0), reply(0x83, &f0),
            reply(0x83, &g1), reply(0x83, &g1), reply(0x83, &f1),
        ],
        "globe",
    );
    let st = api::globe_state(&s).unwrap();
    assert!(st.globe_slots.is_empty());
    assert_eq!(st.fn_slots, vec![53]);
    let st = api::globe_setup(&mut s, 3, None).unwrap();
    assert_eq!(st.globe_slots, vec![3]);
    assert_eq!(api::get_layer(&s, 1).unwrap()[3].hex, "0000006b");
    let json = serde_json::to_string(&st).unwrap();
    assert_eq!(json, r#"{"globeSlots":[3],"fnSlots":[53]}"#);
    let st = api::globe_undo(&mut s).unwrap();
    assert!(st.globe_slots.is_empty());
    assert_eq!(api::get_layer(&s, 0).unwrap()[3].label, "Caps Lock");
}

#[test]
fn globe_setup_on_fn_without_a_new_fn_key_is_refused() {
    let mut s = connected(vec![], "globe-nofn");
    let e = api::globe_setup(&mut s, 53, None).unwrap_err();
    assert!(e.contains("Fn"), "{e}");
}
