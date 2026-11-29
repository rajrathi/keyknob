use keyknob_knob::action::KnobAction;
use keyknob_knob::machub::{MacEvent, MacHub, Verdict};
use keyknob_knob::mackeys::*;
use keyknob_knob::rules::{KnobConfig, KnobEvent, Mods, Rule};
use keyknob_knob::runner::Output;
use keyknob_knob::switcher::{SwitchOut, Switcher};
use keyknob_core::action::Mods as KeyMods;
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Default)]
struct Rec(Vec<(KnobAction, KnobEvent)>, Vec<SwitchOut>);
impl Output for Rec {
    fn run(&mut self, a: &KnobAction, ev: KnobEvent) {
        self.0.push((a.clone(), ev));
    }
    fn switch(&mut self, o: SwitchOut) {
        self.1.push(o);
    }
}
fn sw() -> Arc<Mutex<Switcher>> {
    Arc::new(Mutex::new(Switcher::new()))
}
fn t() -> Instant {
    Instant::now()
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
    let mut h = MacHub::new(KnobConfig::default(), Rec::default(), sw());
    assert_eq!(h.handle(aux(NX_SOUND_UP, true, false), 0, t()), Verdict::Pass);
    assert_eq!(h.handle(aux(NX_SOUND_UP, false, false), 0, t()), Verdict::Pass);
    assert_eq!(h.handle(f15(true), 0, t()), Verdict::Drop);
    assert_eq!(h.handle(f15(false), 0, t()), Verdict::Drop);
    assert_eq!(h.output().0, vec![(KnobAction::Mute, KnobEvent::Press)]);
}

#[test]
fn scroll_rule_drops_the_whole_keystroke() {
    let mut h = MacHub::new(scroll_cfg(), Rec::default(), sw());
    assert_eq!(h.handle(aux(NX_SOUND_DOWN, true, false), 0, t()), Verdict::Drop);
    assert_eq!(h.handle(aux(NX_SOUND_DOWN, true, true), 0, t()), Verdict::Drop, "repeat");
    assert_eq!(h.handle(aux(NX_SOUND_DOWN, false, false), 0, t()), Verdict::Drop, "release");
    assert_eq!(h.output().0, vec![(KnobAction::Scroll { dx: 0, dy: 1 }, KnobEvent::Left)]);
}

#[test]
fn command_held_picks_the_win_row() {
    let mut h = MacHub::new(scroll_cfg(), Rec::default(), sw());
    h.handle(aux(NX_SOUND_UP, true, false), FLAG_COMMAND, t());
    assert_eq!(h.output().0, vec![(KnobAction::Zoom(1), KnobEvent::Right)]);
}

#[test]
fn other_media_keys_and_plain_keys_pass() {
    let mut h = MacHub::new(scroll_cfg(), Rec::default(), sw());
    assert_eq!(h.handle(aux(NX_PLAY, true, false), 0, t()), Verdict::Pass);
    assert_eq!(h.handle(MacEvent::Key { keycode: 0x00, down: true, repeat: false }, 0, t()), Verdict::Pass);
    assert!(h.output().0.is_empty());
}

#[test]
fn disabled_config_is_plain_volume() {
    let mut c = scroll_cfg();
    c.enabled = false;
    let mut h = MacHub::new(c, Rec::default(), sw());
    assert_eq!(h.handle(aux(NX_SOUND_UP, true, false), 0, t()), Verdict::Pass);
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

fn apps_cfg() -> KnobConfig {
    KnobConfig {
        rules: vec![
            rule(Mods::default(), "native", "native", "media:play"),
            rule(Mods { ctrl: true, ..Mods::default() }, "apps:prev", "apps:next", "nothing"),
        ],
        ..KnobConfig::default()
    }
}

#[test]
fn ctrl_turn_opens_switcher_and_release_picks() {
    let mut h = MacHub::new(apps_cfg(), Rec::default(), sw());
    assert_eq!(h.handle(aux(NX_SOUND_UP, true, false), FLAG_CONTROL, t()), Verdict::Drop);
    assert_eq!(h.handle(aux(NX_SOUND_UP, false, false), FLAG_CONTROL, t()), Verdict::Drop);
    assert_eq!(h.output().1, vec![SwitchOut::CmdDown, SwitchOut::Tab { shift: false }]);
    // Keyknob's own ⌘ is now in the flags: still steps (not Normal = volume)
    assert_eq!(h.handle(aux(NX_SOUND_DOWN, true, false), FLAG_CONTROL | FLAG_COMMAND, t()), Verdict::Drop);
    assert_eq!(h.output().1[2], SwitchOut::Tab { shift: true });
    assert_eq!(h.handle(MacEvent::Flags { flags: FLAG_COMMAND }, FLAG_COMMAND, t()), Verdict::Pass);
    assert_eq!(h.output().1.last(), Some(&SwitchOut::CmdUp));
    assert!(h.output().0.is_empty(), "no rule actions ran");
}

#[test]
fn press_while_open_only_closes() {
    let mut h = MacHub::new(apps_cfg(), Rec::default(), sw());
    h.handle(aux(NX_SOUND_UP, true, false), FLAG_CONTROL, t());
    assert_eq!(h.handle(f15(true), FLAG_CONTROL, t()), Verdict::Drop);
    assert_eq!(h.output().1.last(), Some(&SwitchOut::CmdUp));
    assert!(h.output().0.is_empty(), "the press action did not run");
    // closed now: the next press is a press again
    h.handle(f15(true), 0, t());
    assert_eq!(h.output().0, vec![(KnobAction::Media(keyknob_knob::action::MediaKey::PlayPause), KnobEvent::Press)]);
}

#[test]
fn config_change_while_open_releases_cmd() {
    let mut h = MacHub::new(apps_cfg(), Rec::default(), sw());
    h.handle(aux(NX_SOUND_UP, true, false), FLAG_CONTROL, t());
    h.set_config(scroll_cfg());
    assert_eq!(h.output().1.last(), Some(&SwitchOut::CmdUp));
    let mut c = apps_cfg();
    c.enabled = false;
    let mut h = MacHub::new(apps_cfg(), Rec::default(), sw());
    h.handle(aux(NX_SOUND_UP, true, false), FLAG_CONTROL, t());
    h.set_config(c);
    assert_eq!(h.output().1.last(), Some(&SwitchOut::CmdUp));
}

#[test]
fn set_app_selects_app_rule() {
    let mut c = scroll_cfg();
    c.rules.push(Rule {
        app: "com.apple.Safari".into(),
        mods: Mods::default(),
        left: Some(KnobAction::parse("zoom:out").unwrap()),
        right: None,
        press: None,
    });
    let mut h = MacHub::new(c, Rec::default(), sw());
    h.set_app("com.apple.Safari");
    h.handle(aux(NX_SOUND_DOWN, true, false), 0, t());
    h.handle(aux(NX_SOUND_UP, true, false), 0, t());
    assert_eq!(h.output().0, vec![(KnobAction::Zoom(-1), KnobEvent::Left), (KnobAction::Scroll { dx: 0, dy: -1 }, KnobEvent::Right)]);
}

#[test]
fn reopening_right_after_a_timeout_holds_cmd_again() {
    let shared = sw();
    let mut h = MacHub::new(apps_cfg(), Rec::default(), shared.clone());
    h.handle(aux(NX_SOUND_UP, true, false), FLAG_CONTROL, t());
    h.handle(aux(NX_SOUND_UP, false, false), FLAG_CONTROL, t());
    // the output thread closes it (cap) while ⌃ is still down; ⌘ up not posted yet
    let far = t() + std::time::Duration::from_secs(11);
    assert_eq!(shared.lock().unwrap().tick(far, Mods { ctrl: true, ..Mods::default() }), vec![SwitchOut::CmdUp]);
    // next turn: flags still show Keyknob's ⌘
    h.handle(aux(NX_SOUND_UP, true, false), FLAG_CONTROL | FLAG_COMMAND, t());
    assert_eq!(&h.output().1[2..], &[SwitchOut::CmdDown, SwitchOut::Tab { shift: false }]);
}
