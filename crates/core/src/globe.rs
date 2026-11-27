//! A Globe (fn) key for macOS. macOS only honours the Globe usage from Apple
//! keyboards, so the board sends F16 from the chosen key and a
//! Karabiner-Elements rule turns that into fn (see `keyknob_knob::karabiner`).
//!
//! When the chosen key is the keyboard's own Fn, the firmware Fn moves to
//! another key first, on both layers, so neither layer is ever without one.

use crate::action::{Action, Mods};
use crate::layer::{Layer, SLOTS};
use crate::Error;
use serde::Serialize;

pub const F16: Action = Action::Key { mods: Mods(0), usage: 0x6b };

/// Keys that can become Globe: Fn, Caps Lock, Right Ctrl.
pub const GLOBE_SLOTS: [usize; 3] = [53, 3, 59];
/// Where the firmware Fn can move when Globe takes its place: Right Ctrl, Caps Lock.
pub const FN_SLOTS: [usize; 2] = [59, 3];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Write {
    pub layer: u8,
    pub slot: usize,
    pub action: Action,
}

#[derive(Serialize, Clone, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GlobeState {
    /// Base-layer keys that send F16 (= Globe with Keyknob's Karabiner rule).
    pub globe_slots: Vec<usize>,
    /// Base-layer keys that are the firmware Fn.
    pub fn_slots: Vec<usize>,
}

pub fn state(l0: &Layer) -> GlobeState {
    GlobeState { globe_slots: l0.find(|a| *a == F16), fn_slots: l0.find(|a| *a == Action::Fn) }
}

fn push(out: &mut Vec<Write>, l: &Layer, slot: usize, action: Action) {
    if l.get(slot) != action {
        out.push(Write { layer: l.index, slot, action });
    }
}

/// Writes that make `globe` send F16 on both layers. `fn_to` is required (and
/// only used) when `globe` holds the Base layer's only Fn key.
pub fn plan_setup(l0: &Layer, l1: &Layer, globe: usize, fn_to: Option<usize>) -> Result<Vec<Write>, Error> {
    if !GLOBE_SLOTS.contains(&globe) {
        return Err(Error::Parse(format!("slot {globe} can't be the Globe key (choose Fn, Caps Lock or Right Ctrl)")));
    }
    let mut out = Vec::new();
    let replaces_only_fn = l0.get(globe) == Action::Fn && l0.find(|a| *a == Action::Fn).len() == 1;
    if replaces_only_fn {
        let to = fn_to
            .filter(|s| *s != globe && FN_SLOTS.contains(s))
            .ok_or_else(|| Error::Parse("choose another key for the keyboard's Fn (Right Ctrl or Caps Lock) before turning Fn into Globe".into()))?;
        // the Fn layer first: holding the new Fn must land on an Fn key there too
        push(&mut out, l1, to, Action::Fn);
        push(&mut out, l0, to, Action::Fn);
    }
    push(&mut out, l0, globe, F16);
    push(&mut out, l1, globe, F16);
    Ok(out)
}

/// Writes that put back, from the factory layers, every key Globe setup touched:
/// the F16 keys first (which brings Fn home), then any Fn key the factory didn't have.
pub fn plan_undo(l0: &Layer, l1: &Layer, f0: &Layer, f1: &Layer) -> Vec<Write> {
    let mut out = Vec::new();
    for g in l0.find(|a| *a == F16).into_iter().filter(|s| f0.get(*s) != F16) {
        push(&mut out, l0, g, f0.get(g));
        if l1.get(g) == F16 {
            push(&mut out, l1, g, f1.get(g));
        }
    }
    for s in (0..SLOTS - 1).filter(|s| l0.get(*s) == Action::Fn && f0.get(*s) != Action::Fn) {
        push(&mut out, l0, s, f0.get(s));
        if l1.get(s) == Action::Fn && f1.get(s) != Action::Fn {
            push(&mut out, l1, s, f1.get(s));
        }
    }
    out
}
