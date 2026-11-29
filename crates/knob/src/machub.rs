//! macOS knob logic, without macOS: decides for each tapped event whether it
//! goes on or is dropped (and an action run instead). The event-tap glue in
//! `macos/` only converts CGEvents into `MacEvent`s and back.
//!
//! macOS can't tell which keyboard sent a media key, so the volume keys of any
//! keyboard count as knob turns (as on Windows).

use crate::action::KnobAction;
use crate::mackeys::{held, FLAG_COMMAND, KVK_F15, NX_SOUND_DOWN, NX_SOUND_UP};
use crate::rules::{KnobConfig, KnobEvent, Mods};
use crate::runner::{Decision, InputEvent, ModKey, Output, Runner};
use crate::switcher::{SwitchOut, Switcher};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MacEvent {
    /// A media/volume/brightness key (system-defined, aux control).
    Aux { key: u32, down: bool, repeat: bool },
    Key { keycode: u16, down: bool, repeat: bool },
    /// The user's modifier keys changed (flags-changed event).
    Flags { flags: u64 },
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
    /// Shared with the output thread, which closes it on timeouts.
    switcher: Arc<Mutex<Switcher>>,
    config: KnobConfig,
}

fn mods_of(flags: u64) -> Mods {
    let [shift, ctrl, alt, win] = held(flags);
    Mods { shift, ctrl, alt, win }
}

impl<O: Output> MacHub<O> {
    pub fn new(config: KnobConfig, out: O, switcher: Arc<Mutex<Switcher>>) -> Self {
        MacHub { runner: Runner::new(config.clone()), out, swallowed: HashSet::new(), switcher, config }
    }

    /// A changed config (or knob actions turned off) closes the switcher first.
    pub fn set_config(&mut self, c: KnobConfig) {
        if c != self.config {
            self.with_switcher(|s| s.close());
        }
        self.config = c.clone();
        self.runner.set_config(c);
    }

    /// The frontmost app's id (`""` = unknown).
    pub fn set_app(&mut self, app: &str) {
        self.runner.set_app(app);
    }

    /// Runs `f` and hands its keys to the output while still holding the
    /// lock, so the output thread's timeouts can't slip in between.
    fn with_switcher(&mut self, f: impl FnOnce(&mut Switcher) -> Vec<SwitchOut>) {
        let sw = self.switcher.clone();
        let mut guard = sw.lock().unwrap_or_else(|e| e.into_inner());
        for o in f(&mut guard) {
            self.out.switch(o);
        }
    }

    fn switcher_open(&self) -> bool {
        self.switcher.lock().map(|s| s.is_open()).unwrap_or(false)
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
    pub fn handle(&mut self, ev: MacEvent, flags: u64, now: Instant) -> Verdict {
        match ev {
            MacEvent::Flags { flags } => {
                if self.switcher_open() {
                    self.with_switcher(|s| s.mods_changed(mods_of(flags), now));
                }
                Verdict::Pass
            }
            MacEvent::Aux { key, down, repeat } => {
                let turn = match key {
                    NX_SOUND_UP => KnobEvent::Right,
                    NX_SOUND_DOWN => KnobEvent::Left,
                    _ => return Verdict::Pass,
                };
                match (down, repeat) {
                    (true, false) => {
                        let sw = self.switcher.clone();
                        let mut guard = sw.lock().unwrap_or_else(|e| e.into_inner());
                        // Keyknob's own ⌘ isn't the user's: keep it out of the rule lookup
                        let flags = if guard.own_cmd_showing(now) { flags & !FLAG_COMMAND } else { flags };
                        self.sync_mods(flags);
                        // the switcher comes before the rules: while it's open
                        // Keyknob's own ⌘ is in `flags`, and any turn steps it
                        // decide and step under one lock, so the output
                        // thread can't close it in between
                        let apps = match self.runner.action_for(turn) {
                            KnobAction::Apps { next } => Some(next),
                            _ => None,
                        };
                        let step = if guard.is_open() { Some(turn == KnobEvent::Right) } else { apps };
                        if let Some(next) = step {
                            for o in guard.step(next, mods_of(flags), now) {
                                self.out.switch(o);
                            }
                            self.swallowed.insert(key);
                            return Verdict::Drop;
                        }
                        drop(guard);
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
                    if self.switcher_open() {
                        // a press while switching picks the app, nothing else
                        self.with_switcher(|s| s.close());
                    } else {
                        let own = self.switcher.lock().map(|s| s.own_cmd_showing(now)).unwrap_or(false);
                        self.sync_mods(if own { flags & !FLAG_COMMAND } else { flags });
                        self.runner.handle(InputEvent::Knob(KnobEvent::Press), &mut self.out);
                    }
                }
                // F15 is the knob press: never let it reach apps (macOS may
                // treat it as a brightness key)
                Verdict::Drop
            }
            MacEvent::Key { .. } => Verdict::Pass,
        }
    }
}
