//! The app switcher on the knob (macOS ⌘Tab), without macOS: decides when
//! Keyknob's own ⌘ goes down and up. The first step opens the switcher; it
//! picks when the modifier held at that first step is let go, or, if none
//! was held, `IDLE_CLOSE` after the last step. `MAX_OPEN` is a safety cap so
//! a ⌘ can never stay held.

use crate::rules::Mods;
use std::time::{Duration, Instant};

pub const IDLE_CLOSE: Duration = Duration::from_millis(800);
pub const MAX_OPEN: Duration = Duration::from_secs(10);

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

    /// One step; `held` = the user's modifiers now.
    pub fn step(&mut self, next: bool, held: Mods, now: Instant) -> Vec<SwitchOut> {
        let tab = SwitchOut::Tab { shift: !next };
        match &mut self.open {
            Some(o) => {
                o.last = now;
                vec![tab]
            }
            None => {
                let own_cmd = !held.win;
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
        let Some(o) = self.open else { return vec![] };
        if !any(o.release_on) {
            return vec![];
        }
        let held = if o.own_cmd { Mods { win: false, ..held } } else { held };
        let r = o.release_on;
        let still = (r.shift && held.shift) || (r.ctrl && held.ctrl) || (r.alt && held.alt) || (r.win && held.win);
        if still {
            vec![]
        } else {
            self.close()
        }
    }

    /// Idle close (only when no modifier was held at the first step) and the cap.
    pub fn tick(&mut self, now: Instant) -> Vec<SwitchOut> {
        let Some(o) = self.open else { return vec![] };
        let idle = !any(o.release_on) && now.saturating_duration_since(o.last) > IDLE_CLOSE;
        if idle || now.saturating_duration_since(o.opened) > MAX_OPEN {
            self.close()
        } else {
            vec![]
        }
    }

    pub fn close(&mut self) -> Vec<SwitchOut> {
        match self.open.take() {
            Some(o) if o.own_cmd => vec![SwitchOut::CmdUp],
            _ => vec![],
        }
    }
}
