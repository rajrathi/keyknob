use keyknob_knob::action::KnobAction;
use keyknob_knob::rules::{KnobConfig, KnobEvent, Mods, Rule};
use keyknob_knob::runner::{Decision, InputEvent, ModKey, Output, Runner};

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
            rule(Mods { shift: true, ..Mods::default() }, "volume:-1", "volume:+1", "mute"),
        ],
        ..KnobConfig::default()
    }
}
use InputEvent::*;

#[test]
fn defaults_pass_turns_through_and_press_mutes() {
    let mut r = Runner::new(KnobConfig::default());
    let mut out = Rec::default();
    assert_eq!(r.handle(Knob(KnobEvent::Left), &mut out), Decision::PassThrough);
    assert_eq!(r.handle(Knob(KnobEvent::Right), &mut out), Decision::PassThrough);
    assert_eq!(r.handle(Knob(KnobEvent::Press), &mut out), Decision::Swallow);
    assert_eq!(out.0, vec![(KnobAction::Mute, KnobEvent::Press)]);
}

#[test]
fn scroll_rule_swallows_and_runs_once_per_detent() {
    let mut r = Runner::new(scroll_cfg());
    let mut out = Rec::default();
    assert_eq!(r.handle(Knob(KnobEvent::Right), &mut out), Decision::Swallow);
    assert_eq!(out.0, vec![(KnobAction::Scroll { dx: 0, dy: -1 }, KnobEvent::Right)]);
}

#[test]
fn runner_handles_bursts() {
    let mut r = Runner::new(scroll_cfg());
    let mut out = Rec::default();
    for _ in 0..50 {
        r.handle(Knob(KnobEvent::Right), &mut out);
    }
    r.handle(Knob(KnobEvent::Left), &mut out);
    assert_eq!(out.0.len(), 51);
    assert!(out.0[..50].iter().all(|(a, _)| *a == KnobAction::Scroll { dx: 0, dy: -1 }));
    assert_eq!(out.0[50].0, KnobAction::Scroll { dx: 0, dy: 1 });
}

#[test]
fn modifier_state_is_read_per_detent() {
    let mut r = Runner::new(scroll_cfg());
    let mut out = Rec::default();
    assert_eq!(r.handle(Mod { which: ModKey::Shift, down: true }, &mut out), Decision::PassThrough);
    // Shift + right = volume up. The desktop ignores Shift+VolumeUp (COSMIC binds
    // the bare key only), so the helper changes the volume itself.
    assert_eq!(r.handle(Knob(KnobEvent::Right), &mut out), Decision::Swallow);
    r.handle(Mod { which: ModKey::Shift, down: false }, &mut out);
    assert_eq!(r.handle(Knob(KnobEvent::Right), &mut out), Decision::Swallow);
    assert_eq!(
        out.0,
        vec![(KnobAction::Volume(1), KnobEvent::Right), (KnobAction::Scroll { dx: 0, dy: -1 }, KnobEvent::Right)]
    );
}

#[test]
fn left_and_right_shift_are_tracked_separately() {
    let mut r = Runner::new(scroll_cfg());
    let mut out = Rec::default();
    r.handle(Mod { which: ModKey::Shift, down: true }, &mut out);
    r.handle(Mod { which: ModKey::RightShift, down: true }, &mut out);
    r.handle(Mod { which: ModKey::Shift, down: false }, &mut out);
    // right shift still held → still the Shift rule (volume down, run by the helper)
    assert_eq!(r.handle(Knob(KnobEvent::Left), &mut out), Decision::Swallow);
    assert_eq!(out.0, vec![(KnobAction::Volume(-1), KnobEvent::Left)]);
}

#[test]
fn other_media_keys_pass_through() {
    let mut r = Runner::new(scroll_cfg());
    assert_eq!(r.handle(OtherConsumer, &mut Rec::default()), Decision::PassThrough);
}

#[test]
fn disabled_config_passes_everything() {
    let mut cfg = scroll_cfg();
    cfg.enabled = false;
    let mut r = Runner::new(cfg);
    let mut out = Rec::default();
    assert_eq!(r.handle(Knob(KnobEvent::Right), &mut out), Decision::PassThrough);
    // press still behaves like a normal knob (mute)
    r.handle(Knob(KnobEvent::Press), &mut out);
    assert_eq!(out.0, vec![(KnobAction::Mute, KnobEvent::Press)]);
}

#[test]
fn bigger_volume_steps_are_run_not_passed() {
    let mut cfg = KnobConfig::default();
    cfg.rules[0].right = Some(KnobAction::Volume(3));
    let mut r = Runner::new(cfg);
    let mut out = Rec::default();
    assert_eq!(r.handle(Knob(KnobEvent::Right), &mut out), Decision::Swallow);
    assert_eq!(out.0, vec![(KnobAction::Volume(3), KnobEvent::Right)]);
}

#[test]
fn native_turn_with_any_modifier_held_runs_volume_itself() {
    // no rule for Ctrl → falls back to the Normal rule (native), but Ctrl is held
    let mut r = Runner::new(KnobConfig::default());
    let mut out = Rec::default();
    r.handle(Mod { which: ModKey::Ctrl, down: true }, &mut out);
    assert_eq!(r.handle(Knob(KnobEvent::Left), &mut out), Decision::Swallow);
    assert_eq!(r.handle(Knob(KnobEvent::Press), &mut out), Decision::Swallow);
    assert_eq!(out.0, vec![(KnobAction::Volume(-1), KnobEvent::Left), (KnobAction::Mute, KnobEvent::Press)]);
    r.handle(Mod { which: ModKey::Ctrl, down: false }, &mut out);
    assert_eq!(r.handle(Knob(KnobEvent::Left), &mut out), Decision::PassThrough, "no modifier: the key itself still passes");
}
