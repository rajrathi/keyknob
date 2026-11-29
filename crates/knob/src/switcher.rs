//! The app switcher on the knob (macOS ⌘Tab), without macOS: decides when
//! Keyknob's own ⌘ goes down and up. The first step opens the switcher; it
//! picks when the modifier held at that first step is let go, or, if none
//! was held, `IDLE_CLOSE` after the last step. `MAX_OPEN` is a safety cap so
//! a ⌘ can never stay held.

use crate::rules::Mods;
use std::time::{Duration, Instant};

pub const IDLE_CLOSE: Duration = Duration::from_millis(800);
pub const MAX_OPEN: Duration = Duration::from_secs(10);
/// After Keyknob posts its own ⌘ up, the modifier state may still show ⌘ for
/// a moment; a ⌘ seen within this time is still Keyknob's, not the user's.
pub const CMD_SETTLE: Duration = Duration::from_millis(150);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SwitchOut {
    CmdDown,
    /// Tab with ⌘ (and ⇧ for the previous app).
    Tab { shift: bool },
    CmdUp,
}

#[derive(Clone, Copy, Debug)]
struct Open {
    /// Modifiers held at the first step (Keyknob's own ⌘ never counts).
    release_on: Mods,
    /// Keyknob pressed ⌘ itself (the user wasn't holding it).
    own_cmd: bool,
    opened: Instant,
    last: Instant,
}

#[derive(Default, Debug)]
pub struct Switcher {
    open: Option<Open>,
    /// Keyknob's ⌘ up was produced but not posted yet.
    own_up_pending: bool,
    /// When the output thread last posted Keyknob's ⌘ up.
    own_up_at: Option<Instant>,
}

fn any(m: Mods) -> bool {
    m.shift || m.ctrl || m.alt || m.win
}

impl Switcher {
    pub fn new() -> Self {
        Switcher::default()
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Is Keyknob's own ⌘ down (or just released and maybe still showing in
    /// the modifier state)? Then a ⌘ in the flags isn't the user's.
    pub fn own_cmd_showing(&self, now: Instant) -> bool {
        self.open.is_some_and(|o| o.own_cmd)
            || self.own_up_pending
            || self.own_up_at.is_some_and(|t| now.saturating_duration_since(t) < CMD_SETTLE)
    }

    /// One step; `held` = the user's modifiers now.
    pub fn step(&mut self, next: bool, held: Mods, now: Instant) -> Vec<SwitchOut> {
        let tab = SwitchOut::Tab { shift: !next };
        match &mut self.open {
            Some(o) => {
                o.last = now;
                vec![tab]
            }
            None => {
                let settling = self.own_cmd_showing(now);
                let own_cmd = settling || !held.win;
                let held = if settling { Mods { win: false, ..held } } else { held };
                self.open = Some(Open { release_on: held, own_cmd, opened: now, last: now });
                if own_cmd {
                    vec![SwitchOut::CmdDown, tab]
                } else {
                    vec![tab]
                }
            }
        }
    }

    /// The user's modifiers changed. While Keyknob holds its own ⌘, `held.win`
    /// is Keyknob's and is ignored.
    pub fn mods_changed(&mut self, held: Mods, _now: Instant) -> Vec<SwitchOut> {
        match self.open {
            Some(o) if released(o, held) => self.close(),
            _ => vec![],
        }
    }

    /// Run often by the output thread with the modifiers held now: idle close
    /// (only when no modifier was held at the first step), a held modifier
    /// that's gone (in case its release event was missed), and the cap.
    pub fn tick(&mut self, now: Instant, held: Mods) -> Vec<SwitchOut> {
        let Some(o) = self.open else { return vec![] };
        let idle = !any(o.release_on) && now.saturating_duration_since(o.last) > IDLE_CLOSE;
        if idle || released(o, held) || now.saturating_duration_since(o.opened) > MAX_OPEN {
            self.close()
        } else {
            vec![]
        }
    }

    pub fn close(&mut self) -> Vec<SwitchOut> {
        match self.open.take() {
            Some(o) if o.own_cmd => {
                self.own_up_pending = true;
                vec![SwitchOut::CmdUp]
            }
            _ => vec![],
        }
    }

    /// The output thread posted Keyknob's ⌘ up.
    pub fn cmd_up_posted(&mut self, now: Instant) {
        self.own_up_pending = false;
        self.own_up_at = Some(now);
    }
}

/// Was a modifier held at the first step, and is none of them held any more?
/// While Keyknob holds its own ⌘, `held.win` is Keyknob's and is ignored.
fn released(o: Open, held: Mods) -> bool {
    let r = o.release_on;
    if !any(r) {
        return false;
    }
    let held = if o.own_cmd { Mods { win: false, ..held } } else { held };
    !((r.shift && held.shift) || (r.ctrl && held.ctrl) || (r.alt && held.alt) || (r.win && held.win))
}
