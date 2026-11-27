//! macOS knob logic, without macOS: decides for each tapped event whether it
//! goes on or is dropped (and an action run instead). The event-tap glue in
//! `macos/` only converts CGEvents into `MacEvent`s and back.
//!
//! macOS can't tell which keyboard sent a media key, so the volume keys of any
//! keyboard count as knob turns (as on Windows).

use crate::mackeys::{held, KVK_F15, NX_SOUND_DOWN, NX_SOUND_UP};
use crate::rules::{KnobConfig, KnobEvent};
use crate::runner::{Decision, InputEvent, ModKey, Output, Runner};
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MacEvent {
    /// A media/volume/brightness key (system-defined, aux control).
    Aux { key: u32, down: bool, repeat: bool },
    Key { keycode: u16, down: bool, repeat: bool },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    Pass,
    Drop,
}

pub struct MacHub<O: Output> {
    runner: Runner,
    out: O,
    /// Volume keys whose press was dropped, so their repeats/release are too.
    swallowed: HashSet<u32>,
}

impl<O: Output> MacHub<O> {
    pub fn new(config: KnobConfig, out: O) -> Self {
        MacHub { runner: Runner::new(config), out, swallowed: HashSet::new() }
    }

    pub fn set_config(&mut self, c: KnobConfig) {
        self.runner.set_config(c);
    }

    pub fn output(&self) -> &O {
        &self.out
    }

    fn sync_mods(&mut self, flags: u64) {
        let [shift, ctrl, alt, win] = held(flags);
        for (which, down) in [
            (ModKey::Shift, shift),
            (ModKey::Ctrl, ctrl),
            (ModKey::Alt, alt),
            (ModKey::Win, win),
            (ModKey::RightShift, false),
            (ModKey::RightCtrl, false),
            (ModKey::RightAlt, false),
            (ModKey::RightWin, false),
        ] {
            self.runner.handle(InputEvent::Mod { which, down }, &mut self.out);
        }
    }

    /// `flags` = the modifier keys held right now (CGEventFlags).
    pub fn handle(&mut self, ev: MacEvent, flags: u64) -> Verdict {
        match ev {
            MacEvent::Aux { key, down, repeat } => {
                let turn = match key {
                    NX_SOUND_UP => KnobEvent::Right,
                    NX_SOUND_DOWN => KnobEvent::Left,
                    _ => return Verdict::Pass,
                };
                match (down, repeat) {
                    (true, false) => {
                        self.sync_mods(flags);
                        if self.runner.handle(InputEvent::Knob(turn), &mut self.out) == Decision::Swallow {
                            self.swallowed.insert(key);
                            Verdict::Drop
                        } else {
                            self.swallowed.remove(&key);
                            Verdict::Pass
                        }
                    }
                    (true, true) => {
                        if self.swallowed.contains(&key) {
                            Verdict::Drop
                        } else {
                            Verdict::Pass
                        }
                    }
                    (false, _) => {
                        if self.swallowed.remove(&key) {
                            Verdict::Drop
                        } else {
                            Verdict::Pass
                        }
                    }
                }
            }
            MacEvent::Key { keycode: KVK_F15, down, repeat } => {
                if down && !repeat {
                    self.sync_mods(flags);
                    self.runner.handle(InputEvent::Knob(KnobEvent::Press), &mut self.out);
                }
                // F15 is the knob press: never let it reach apps (macOS may
                // treat it as a brightness key)
                Verdict::Drop
            }
            MacEvent::Key { .. } => Verdict::Pass,
        }
    }
}
