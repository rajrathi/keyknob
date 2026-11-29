//! Turns input events into "pass through" or "swallow and run an action".

use crate::action::KnobAction;
pub use crate::rules::KnobEvent;
use crate::rules::{KnobConfig, Mods};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ModKey {
    Shift,
    RightShift,
    Ctrl,
    RightCtrl,
    Alt,
    RightAlt,
    Win,
    RightWin,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InputEvent {
    Knob(KnobEvent),
    Mod { which: ModKey, down: bool },
    /// Any other key on the grabbed media-key node (Play/Pause, Fn+F10 Mute…).
    OtherConsumer,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Decision {
    PassThrough,
    Swallow,
}

pub trait Output {
    fn run(&mut self, a: &KnobAction, ev: KnobEvent);
    /// App-switcher keys (macOS only; elsewhere nothing).
    fn switch(&mut self, _o: crate::switcher::SwitchOut) {}
}

pub struct Runner {
    config: KnobConfig,
    held: [bool; 8],
    /// Frontmost app id (`""` = unknown / not tracked on this OS).
    app: String,
}

impl Runner {
    pub fn new(config: KnobConfig) -> Self {
        Runner { config, held: [false; 8], app: String::new() }
    }

    pub fn set_app(&mut self, app: &str) {
        if self.app != app {
            self.app = app.to_string();
        }
    }

    /// What `ev` would do now (app, held mods), `Native` when knob actions are off.
    pub fn action_for(&self, ev: KnobEvent) -> KnobAction {
        if self.config.enabled {
            self.config.resolve(&self.app, self.mods(), ev)
        } else {
            KnobAction::Native
        }
    }

    pub fn set_config(&mut self, config: KnobConfig) {
        self.config = config;
    }

    fn mods(&self) -> Mods {
        let h = &self.held;
        Mods { shift: h[0] || h[1], ctrl: h[2] || h[3], alt: h[4] || h[5], win: h[6] || h[7] }
    }

    pub fn handle(&mut self, ev: InputEvent, out: &mut dyn Output) -> Decision {
        match ev {
            InputEvent::Mod { which, down } => {
                self.held[which as usize] = down;
                Decision::PassThrough
            }
            InputEvent::OtherConsumer => Decision::PassThrough,
            InputEvent::Knob(e) => {
                let a = self.action_for(e);
                let native = matches!(
                    (&a, e),
                    (KnobAction::Native, _)
                        | (KnobAction::Volume(1), KnobEvent::Right)
                        | (KnobAction::Volume(-1), KnobEvent::Left)
                );
                // Desktops only bind the bare volume keys, so with a modifier
                // held a passed-through key would do nothing: run it ourselves.
                let mods_held = self.mods() != Mods::default();
                match (native, e) {
                    // The press arrives as F15, which does nothing by itself: a
                    // "normal" press has to be emulated.
                    (true, KnobEvent::Press) => {
                        out.run(&KnobAction::Mute, e);
                        Decision::Swallow
                    }
                    (true, _) if mods_held => {
                        out.run(&KnobAction::Volume(if e == KnobEvent::Right { 1 } else { -1 }), e);
                        Decision::Swallow
                    }
                    (true, _) => Decision::PassThrough,
                    (false, _) => {
                        out.run(&a, e);
                        Decision::Swallow
                    }
                }
            }
        }
    }
}

/// Work for the output thread, in order.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Job {
    Run(KnobAction, KnobEvent),
    Switch(crate::switcher::SwitchOut),
}

/// Hands actions to another thread, so an input callback (macOS event tap)
/// returns at once; the receiver runs them with the real output.
pub struct ChannelOutput(pub std::sync::mpsc::Sender<Job>);

impl Output for ChannelOutput {
    fn run(&mut self, a: &KnobAction, ev: KnobEvent) {
        let _ = self.0.send(Job::Run(a.clone(), ev));
    }
    fn switch(&mut self, o: crate::switcher::SwitchOut) {
        let _ = self.0.send(Job::Switch(o));
    }
}
