use keyknob_knob::action::KnobAction;
use keyknob_knob::machub::{MacEvent, MacHub, Verdict};
use keyknob_knob::mackeys::*;
use keyknob_knob::rules::{KnobConfig, KnobEvent, Mods, Rule};
use keyknob_knob::runner::Output;
use keyknob_core::action::Mods as KeyMods;

#[derive(Default)]
struct Rec(Vec<(KnobAction, KnobEvent)>);
impl Output for Rec {
    fn run(&mut self, a: &KnobAction, ev: KnobEvent) {
        self.0.push((a.clone(), ev));
    }
}

fn rule(mods: Mods, l: &str, r: &str, p: &str) -> Rule {
    let a = |s: &str| KnobAction::parse(s).unwrap();
    Rule { app: "*".into(), mods, left: Some(a(l)), right: Some(a(r)), press: Some(a(p)) }
}
fn scroll_cfg() -> KnobConfig {
    KnobConfig {
        rules: vec![
            rule(Mods::default(), "scroll:up", "scroll:down", "media:play"),
            rule(Mods { win: true, ..Mods::default() }, "zoom:out", "zoom:in", "nothing"),
        ],
        ..KnobConfig::default()
    }
}
fn aux(key: u32, down: bool, repeat: bool) -> MacEvent {
    MacEvent::Aux { key, down, repeat }
}
fn f15(down: bool) -> MacEvent {
    MacEvent::Key { keycode: KVK_F15, down, repeat: false }
}

#[test]
fn aux_data1_roundtrip() {
    for key in [NX_SOUND_UP, NX_SOUND_DOWN, NX_MUTE, NX_PLAY] {
        for down in [true, false] {
            assert_eq!(decode_aux(encode_aux(key, down)), AuxKey { key, down, repeat: false });
        }
    }
    // a held key's auto-repeat: state 0x0a with bit 0 set
    assert_eq!(decode_aux((1 << 16) | 0x0a01), AuxKey { key: NX_SOUND_DOWN, down: true, repeat: true });
}

#[test]
fn default_config_lets_volume_through_and_press_mutes() {
    let mut h = MacHub::new(KnobConfig::default(), Rec::default());
    assert_eq!(h.handle(aux(NX_SOUND_UP, true, false), 0), Verdict::Pass);
    assert_eq!(h.handle(aux(NX_SOUND_UP, false, false), 0), Verdict::Pass);
    assert_eq!(h.handle(f15(true), 0), Verdict::Drop);
    assert_eq!(h.handle(f15(false), 0), Verdict::Drop);
    assert_eq!(h.output().0, vec![(KnobAction::Mute, KnobEvent::Press)]);
}

#[test]
fn scroll_rule_drops_the_whole_keystroke() {
    let mut h = MacHub::new(scroll_cfg(), Rec::default());
    assert_eq!(h.handle(aux(NX_SOUND_DOWN, true, false), 0), Verdict::Drop);
    assert_eq!(h.handle(aux(NX_SOUND_DOWN, true, true), 0), Verdict::Drop, "repeat");
    assert_eq!(h.handle(aux(NX_SOUND_DOWN, false, false), 0), Verdict::Drop, "release");
    assert_eq!(h.output().0, vec![(KnobAction::Scroll { dx: 0, dy: 1 }, KnobEvent::Left)]);
}

#[test]
fn command_held_picks_the_win_row() {
    let mut h = MacHub::new(scroll_cfg(), Rec::default());
    h.handle(aux(NX_SOUND_UP, true, false), FLAG_COMMAND);
    assert_eq!(h.output().0, vec![(KnobAction::Zoom(1), KnobEvent::Right)]);
}

#[test]
fn other_media_keys_and_plain_keys_pass() {
    let mut h = MacHub::new(scroll_cfg(), Rec::default());
    assert_eq!(h.handle(aux(NX_PLAY, true, false), 0), Verdict::Pass);
    assert_eq!(h.handle(MacEvent::Key { keycode: 0x00, down: true, repeat: false }, 0), Verdict::Pass);
    assert!(h.output().0.is_empty());
}

#[test]
fn disabled_config_is_plain_volume() {
    let mut c = scroll_cfg();
    c.enabled = false;
    let mut h = MacHub::new(c, Rec::default());
    assert_eq!(h.handle(aux(NX_SOUND_UP, true, false), 0), Verdict::Pass);
    assert!(h.output().0.is_empty());
}

#[test]
fn kvk_table_spot_checks() {
    assert_eq!(hid_to_kvk(0x04), Some(0x00)); // A
    assert_eq!(hid_to_kvk(0x1d), Some(0x06)); // Z
    assert_eq!(hid_to_kvk(0x1e), Some(0x12)); // 1
    assert_eq!(hid_to_kvk(0x27), Some(0x1d)); // 0
    assert_eq!(hid_to_kvk(0x3a), Some(0x7a)); // F1
    assert_eq!(hid_to_kvk(0x45), Some(0x6f)); // F12
    assert_eq!(hid_to_kvk(0x6a), Some(KVK_F15));
    assert_eq!(hid_to_kvk(0x6b), Some(0x6a)); // F16
    assert_eq!(hid_to_kvk(0x2b), Some(0x30)); // Tab
    assert_eq!(hid_to_kvk(0x50), Some(0x7b)); // Left
    // every letter and digit has a distinct code
    let mut v: Vec<u16> = (0x04..=0x27).map(|u| hid_to_kvk(u).unwrap()).collect();
    v.sort();
    v.dedup();
    assert_eq!(v.len(), 36);
}

#[test]
fn combos_use_command_for_win() {
    let c = combo("win+shift+4").unwrap();
    assert_eq!(c.flags, FLAG_COMMAND | FLAG_SHIFT);
    assert_eq!(c.key, Some(0x15));
    assert_eq!(c.mod_keys, [None, None, Some(0x38), Some(0x37)]);
    assert_eq!(combo("ctrl+tab").unwrap().flags, FLAG_CONTROL);
    let bare = combo("win").unwrap();
    assert_eq!((bare.key, bare.flags), (None, FLAG_COMMAND));
    assert_eq!(mods_to_flags(KeyMods(KeyMods::ALT)), FLAG_OPTION);
}
