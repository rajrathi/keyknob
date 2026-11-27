//! Platform-neutral core of the input backend: which devices to grab or just
//! listen to, and what to do with each frame of events. The Linux glue in
//! `linux/` only moves events between evdev/uinput and this.

use crate::keys::{
    KEY_LEFTALT, KEY_LEFTCTRL, KEY_LEFTMETA, KEY_LEFTSHIFT, KEY_RIGHTALT, KEY_RIGHTCTRL, KEY_RIGHTMETA, KEY_RIGHTSHIFT,
};
use crate::rules::{KnobConfig, KnobEvent};
use crate::runner::{Decision, InputEvent, ModKey, Output, Runner};
use std::collections::{HashMap, HashSet};

pub const EV_SYN: u16 = 0;
pub const EV_KEY: u16 = 1;
pub const EV_REL: u16 = 2;
pub const EV_MSC: u16 = 4;
pub const KEY_MUTE: u16 = 113;
pub const KEY_VOLUMEDOWN: u16 = 114;
pub const KEY_VOLUMEUP: u16 = 115;
pub const KEY_F15: u16 = 185;
const KEY_A: u16 = 30;

/// Keyboard (cable), 2.4G receiver, Bluetooth (seen on macOS: 3554:fa07).
pub const KNOWN_IDS: [(u16, u16); 3] = [(0x258a, 0x010c), (0x3554, 0xfa09), (0x3554, 0xfa07)];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RawEvent {
    pub kind: u16,
    pub code: u16,
    pub value: i32,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DevInfo {
    pub path: String,
    pub name: String,
    pub vendor: u16,
    pub product: u16,
    pub keys: Vec<u16>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    /// Media-key node: taken exclusively, re-emitted through a clone.
    Grab,
    /// Keyboard node: read alongside the desktop for F15 and modifiers.
    Listen,
    Ignore,
}

pub fn role(d: &DevInfo) -> Role {
    role_for(d, &KNOWN_IDS)
}

pub fn role_for(d: &DevInfo, ids: &[(u16, u16)]) -> Role {
    if !ids.contains(&(d.vendor, d.product)) || d.name.starts_with("Keyknob") {
        return Role::Ignore;
    }
    let has = |k: u16| d.keys.contains(&k);
    if has(KEY_A) || has(KEY_F15) {
        Role::Listen
    } else if has(KEY_VOLUMEUP) {
        Role::Grab
    } else {
        Role::Ignore
    }
}

/// Devices in `scan` that aren't attached yet and are worth attaching.
pub fn plan_attach(scan: &[DevInfo], attached: &HashSet<String>) -> Vec<(DevInfo, Role)> {
    plan_attach_for(scan, attached, &KNOWN_IDS)
}

pub fn plan_attach_for(scan: &[DevInfo], attached: &HashSet<String>, ids: &[(u16, u16)]) -> Vec<(DevInfo, Role)> {
    scan.iter()
        .filter(|d| !attached.contains(&d.path))
        .map(|d| (d.clone(), role_for(d, ids)))
        .filter(|(_, r)| *r != Role::Ignore)
        .collect()
}

pub trait Sink {
    /// Emits a batch; the implementation appends SYN_REPORT.
    fn emit(&mut self, evs: &[RawEvent]);
}

struct Grabbed {
    sink: Box<dyn Sink>,
    /// Keys whose press we swallowed, so their repeat/release is swallowed too.
    swallowed: HashSet<u16>,
}

pub struct Hub<O: Output> {
    runner: Runner,
    out: O,
    grabbed: HashMap<String, Grabbed>,
}

fn mod_key(code: u16) -> Option<ModKey> {
    Some(match code {
        KEY_LEFTSHIFT => ModKey::Shift,
        KEY_RIGHTSHIFT => ModKey::RightShift,
        KEY_LEFTCTRL => ModKey::Ctrl,
        KEY_RIGHTCTRL => ModKey::RightCtrl,
        KEY_LEFTALT => ModKey::Alt,
        KEY_RIGHTALT => ModKey::RightAlt,
        KEY_LEFTMETA => ModKey::Win,
        KEY_RIGHTMETA => ModKey::RightWin,
        _ => return None,
    })
}

impl<O: Output> Hub<O> {
    pub fn new(runner: Runner, out: O) -> Self {
        Hub { runner, out, grabbed: HashMap::new() }
    }

    pub fn set_config(&mut self, c: KnobConfig) {
        self.runner.set_config(c);
    }

    pub fn output(&self) -> &O {
        &self.out
    }

    pub fn attach_grabbed(&mut self, path: &str, sink: Box<dyn Sink>) {
        self.grabbed.insert(path.to_string(), Grabbed { sink, swallowed: HashSet::new() });
    }

    pub fn detach(&mut self, path: &str) {
        self.grabbed.remove(path);
    }

    pub fn on_frame(&mut self, path: &str, role: Role, frame: &[RawEvent]) {
        match role {
            Role::Listen => self.on_listen(frame),
            Role::Grab => self.on_grab(path, frame),
            Role::Ignore => {}
        }
    }

    fn on_listen(&mut self, frame: &[RawEvent]) {
        for e in frame.iter().filter(|e| e.kind == EV_KEY) {
            if e.code == KEY_F15 && e.value == 1 {
                self.runner.handle(InputEvent::Knob(KnobEvent::Press), &mut self.out);
            } else if let (Some(which), 0 | 1) = (mod_key(e.code), e.value) {
                self.runner.handle(InputEvent::Mod { which, down: e.value == 1 }, &mut self.out);
            }
        }
    }

    fn on_grab(&mut self, path: &str, frame: &[RawEvent]) {
        let Some(g) = self.grabbed.get_mut(path) else { return };
        let mut pass = Vec::new();
        for e in frame {
            match e.kind {
                EV_SYN | EV_MSC => {}
                EV_KEY => {
                    let knob = match e.code {
                        KEY_VOLUMEUP => Some(KnobEvent::Right),
                        KEY_VOLUMEDOWN => Some(KnobEvent::Left),
                        _ => None,
                    };
                    let keep = match (knob, e.value) {
                        (Some(k), 1) => {
                            let d = self.runner.handle(InputEvent::Knob(k), &mut self.out);
                            if d == Decision::Swallow {
                                g.swallowed.insert(e.code);
                            } else {
                                g.swallowed.remove(&e.code);
                            }
                            d == Decision::PassThrough
                        }
                        (Some(_), 0) => !g.swallowed.remove(&e.code),
                        (Some(_), _) => !g.swallowed.contains(&e.code),
                        (None, _) => {
                            self.runner.handle(InputEvent::OtherConsumer, &mut self.out);
                            true
                        }
                    };
                    if keep {
                        pass.push(*e);
                    }
                }
                _ => pass.push(*e),
            }
        }
        if !pass.is_empty() {
            g.sink.emit(&pass);
        }
    }
}
