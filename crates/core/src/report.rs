//! Human-readable Phase 0 probe report.

use crate::action::Action;
use crate::layer::Layer;
use crate::led::LedBlock;
use std::fmt::Write;

const KNOB_CODES: [u16; 3] = [0xe9, 0xea, 0xe2];

fn line(l: &Layer, slot: usize) -> String {
    let a = l.get(slot);
    format!("L{} slot {slot}: {} {}", l.index, hex::encode(a.to_bytes()), a.describe())
}

/// `layers[i]` is `None` when layer i couldn't be read.
pub fn format_probe(layers: &[Option<Layer>], led: Option<&LedBlock>) -> String {
    let mut r = String::new();
    let ok: Vec<&Layer> = layers.iter().flatten().collect();
    for (i, l) in layers.iter().enumerate() {
        match l {
            None => writeln!(r, "Layer {i}: could not be read").unwrap(),
            Some(l) => {
                writeln!(r, "Layer {i}:").unwrap();
                for s in l.find(|a| *a != Action::Disabled) {
                    writeln!(r, "  {}", line(l, s)).unwrap();
                }
            }
        }
    }

    writeln!(r, "\nKnob candidates (Volume Up/Down, Mute):").unwrap();
    for l in &ok {
        for s in l.find(|a| matches!(a, Action::Consumer(c) if KNOB_CODES.contains(c))) {
            writeln!(r, "  L{} slot {s} {}", l.index, l.get(s).describe()).unwrap();
        }
    }

    writeln!(r, "\nModifier keys (how the board encodes them):").unwrap();
    if let Some(l0) = ok.iter().find(|l| l.index == 0) {
        let is_mod = |a: &Action| match *a {
            Action::Key { mods, usage } => (0xe0..=0xe7).contains(&usage) || (usage == 0 && mods.0 != 0),
            _ => false,
        };
        for s in l0.find(is_mod) {
            writeln!(r, "  {}", line(l0, s)).unwrap();
        }
    }

    writeln!(r, "\nUnknown codes:").unwrap();
    for l in &ok {
        for s in l.find(|a| matches!(a, Action::Unknown(_))) {
            writeln!(r, "  {}", line(l, s)).unwrap();
        }
    }

    match led {
        Some(b) => writeln!(
            r,
            "\nLED block: effect {}, sleep code {}, firmware-mode flag {}\n  {}",
            b.effect(),
            b.sleep_code(),
            b.firmware_mode_flag(),
            hex::encode(b.as_bytes())
        )
        .unwrap(),
        None => writeln!(r, "\nLED block: could not be read").unwrap(),
    }
    r
}
