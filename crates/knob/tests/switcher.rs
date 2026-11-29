use keyknob_knob::rules::Mods;
use keyknob_knob::switcher::{SwitchOut::*, Switcher, CMD_SETTLE, IDLE_CLOSE, MAX_OPEN};
use std::time::{Duration, Instant};

const NONE: Mods = Mods { shift: false, ctrl: false, alt: false, win: false };
const CTRL: Mods = Mods { ctrl: true, ..NONE };
const WIN: Mods = Mods { win: true, ..NONE };
const CTRL_WIN: Mods = Mods { ctrl: true, win: true, ..NONE };

fn ms(t0: Instant, n: u64) -> Instant {
    t0 + Duration::from_millis(n)
}

#[test]
fn opens_with_own_cmd_and_steps() {
    let t0 = Instant::now();
    let mut s = Switcher::new();
    assert!(!s.is_open());
    assert_eq!(s.step(true, NONE, t0), vec![CmdDown, Tab { shift: false }]);
    assert!(s.is_open());
    assert_eq!(s.step(false, NONE, ms(t0, 100)), vec![Tab { shift: true }]);
}

#[test]
fn idle_close_only_without_held_mod() {
    assert_eq!(IDLE_CLOSE, Duration::from_millis(800));
    let t0 = Instant::now();
    let mut s = Switcher::new();
    s.step(true, NONE, t0);
    assert_eq!(s.tick(ms(t0, 700), NONE), vec![]);
    assert_eq!(s.tick(ms(t0, 801), NONE), vec![CmdUp]);
    assert!(!s.is_open());

    let mut s = Switcher::new();
    s.step(true, CTRL, t0);
    assert_eq!(s.tick(ms(t0, 5000), CTRL), vec![]);
    assert!(s.is_open());
}

#[test]
fn idle_timer_restarts_on_each_step() {
    let t0 = Instant::now();
    let mut s = Switcher::new();
    s.step(true, NONE, t0);
    s.step(true, NONE, ms(t0, 600));
    assert_eq!(s.tick(ms(t0, 1000), NONE), vec![]);
    assert_eq!(s.tick(ms(t0, 1401), NONE), vec![CmdUp]);
}

#[test]
fn releasing_held_mod_picks() {
    let t0 = Instant::now();
    let mut s = Switcher::new();
    assert_eq!(s.step(true, CTRL, t0), vec![CmdDown, Tab { shift: false }]);
    // Keyknob's own ⌘ shows up in the flags: ignored
    assert_eq!(s.mods_changed(CTRL_WIN, ms(t0, 10)), vec![]);
    assert!(s.is_open());
    assert_eq!(s.mods_changed(WIN, ms(t0, 20)), vec![CmdUp]);
    assert!(!s.is_open());
}

#[test]
fn user_cmd_means_no_own_cmd() {
    let t0 = Instant::now();
    let mut s = Switcher::new();
    assert_eq!(s.step(true, WIN, t0), vec![Tab { shift: false }]);
    assert_eq!(s.step(true, WIN, ms(t0, 50)), vec![Tab { shift: false }]);
    assert_eq!(s.mods_changed(NONE, ms(t0, 100)), vec![]);
    assert!(!s.is_open());
}

#[test]
fn cap_closes_even_with_held_mod() {
    assert_eq!(MAX_OPEN, Duration::from_secs(10));
    let t0 = Instant::now();
    let mut s = Switcher::new();
    s.step(true, CTRL, t0);
    s.step(true, CTRL, ms(t0, 9000));
    assert_eq!(s.tick(ms(t0, 9500), CTRL), vec![]);
    assert_eq!(s.tick(t0 + MAX_OPEN + Duration::from_millis(1), CTRL), vec![CmdUp]);
}

#[test]
fn close_is_idempotent() {
    let t0 = Instant::now();
    let mut s = Switcher::new();
    assert_eq!(s.close(), vec![]);
    s.step(true, NONE, t0);
    assert_eq!(s.close(), vec![CmdUp]);
    assert_eq!(s.close(), vec![]);
    assert_eq!(s.tick(ms(t0, 5000), NONE), vec![]);
    assert_eq!(s.mods_changed(NONE, ms(t0, 5000)), vec![]);
}

#[test]
fn tick_closes_when_the_held_mod_is_gone_even_if_its_release_was_missed() {
    let t0 = Instant::now();
    let mut s = Switcher::new();
    s.step(true, CTRL, t0);
    assert_eq!(s.tick(ms(t0, 100), CTRL_WIN), vec![]); // own ⌘ ignored, ⌃ still down
    assert_eq!(s.tick(ms(t0, 200), WIN), vec![CmdUp]); // ⌃ gone (only Keyknob's ⌘ left)
}

#[test]
fn keyknobs_own_cmd_is_not_taken_for_the_users_while_it_settles() {
    assert_eq!(CMD_SETTLE, Duration::from_millis(150));
    let t0 = Instant::now();
    let mut s = Switcher::new();
    s.step(true, NONE, t0);
    assert_eq!(s.close(), vec![CmdUp]);
    // ⌘ up still queued: the ⌘ in the flags is Keyknob's
    assert_eq!(s.step(true, WIN, ms(t0, 10)), vec![CmdDown, Tab { shift: false }]);
    assert_eq!(s.close(), vec![CmdUp]);
    s.cmd_up_posted(ms(t0, 20));
    // just posted: the flags may not have caught up yet
    assert_eq!(s.step(true, WIN, ms(t0, 100)), vec![CmdDown, Tab { shift: false }]);
    assert_eq!(s.close(), vec![CmdUp]);
    s.cmd_up_posted(ms(t0, 110));
    // long after: a held ⌘ is the user's
    assert_eq!(s.step(true, WIN, ms(t0, 400)), vec![Tab { shift: false }]);
}
