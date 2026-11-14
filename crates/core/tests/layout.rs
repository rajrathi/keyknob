use keyknob_core::action::{Action, Mods};
use keyknob_core::layer::Layer;
use keyknob_core::layout::*;
use std::collections::{BTreeMap, HashSet};

fn factory(i: u8) -> Layer {
    let hex = include_str!("fixtures/f75pro-layer0.hex");
    let hex1 = include_str!("fixtures/f75pro-layer1.hex");
    let h = if i == 0 { hex } else { hex1 };
    Layer::parse(i, &hex::decode(h.trim()).unwrap()).unwrap()
}

#[test]
fn has_81_keys_with_unique_slots() {
    assert_eq!(keys().len(), 81);
    let slots: HashSet<usize> = keys().iter().map(|k| k.slot).collect();
    assert_eq!(slots.len(), 81);
    assert!(keys().iter().all(|k| k.slot < 127));
}

#[test]
fn knob_is_slot_84() {
    let k = keys().iter().find(|k| k.slot == KNOB_SLOT).unwrap();
    assert_eq!(k.label, "Knob");
    assert_eq!(KNOB_SLOT, 84);
}

#[test]
fn rows_do_not_overlap_and_fit_16_units() {
    let mut rows: BTreeMap<u32, Vec<&KeyPos>> = BTreeMap::new();
    for k in keys() {
        rows.entry((k.y * 100.0) as u32).or_default().push(k);
    }
    assert_eq!(rows.len(), 6);
    for (y, mut r) in rows {
        r.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap());
        for w in r.windows(2) {
            assert!(w[0].x + w[0].w <= w[1].x + 1e-4, "row {y}: {} overlaps {}", w[0].label, w[1].label);
        }
        let last = r.last().unwrap();
        assert!(last.x + last.w <= WIDTH_UNITS + 1e-4, "row {y} too wide");
    }
}

#[test]
fn every_key_is_mapped_on_the_factory_board() {
    let l = factory(0);
    for k in keys() {
        assert_ne!(l.get(k.slot), Action::Disabled, "{} (slot {}) is empty on the board", k.label, k.slot);
    }
    assert_eq!(l.get(0), Action::Key { mods: Mods(0), usage: 0x29 });
    assert_eq!(l.get(53), Action::Fn);
    assert_eq!(l.get(84), Action::Firmware(0x1d));
    // a few legends line up with what the board actually sends
    for (slot, usage) in [(20usize, 0x08u8), (81, 0x28), (85, 0x4c), (88, 0x4d), (77, 0x50)] {
        assert_eq!(l.get(slot), Action::Key { mods: Mods(0), usage }, "slot {slot}");
    }
    assert_eq!(factory(1).get(78), Action::Consumer(0xe9));
}
