//! One key layer: 128 slots × 4 bytes, slot 127 = end marker.

use crate::action::{Action, Mods};
use crate::Error;

pub const SLOTS: usize = 128;
pub const LAYER_BYTES: usize = SLOTS * 4;
pub const END_MARKER: [u8; 4] = [0, 0, 0x5a, 0xa5];
const RESERVED_SLOT: usize = SLOTS - 1;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Layer {
    pub index: u8,
    bytes: [u8; LAYER_BYTES],
}

impl Layer {
    pub fn parse(index: u8, bytes: &[u8]) -> Result<Layer, Error> {
        let bytes: [u8; LAYER_BYTES] = bytes
            .try_into()
            .map_err(|_| Error::BadLayer(format!("layer {index}: {} bytes, expected 512", bytes.len())))?;
        if bytes[LAYER_BYTES - 4..] != END_MARKER {
            return Err(Error::BadLayer(format!(
                "layer {index}: end marker is {}, expected 00005aa5",
                hex::encode(&bytes[LAYER_BYTES - 4..])
            )));
        }
        Ok(Layer { index, bytes })
    }

    /// Layer 0 must have Esc in slot 0; that's how we know we're talking to an F75 layout.
    pub fn check_sane(&self) -> Result<(), Error> {
        let esc = Action::Key { mods: Mods(0), usage: 0x29 };
        if self.index == 0 && self.get(0) != esc {
            return Err(Error::BadLayer(format!(
                "layer 0 slot 0 is {}, expected Esc (00000029); not the expected keyboard layout",
                hex::encode(self.get(0).to_bytes())
            )));
        }
        Ok(())
    }

    pub fn get(&self, slot: usize) -> Action {
        let i = slot * 4;
        Action::from_bytes([self.bytes[i], self.bytes[i + 1], self.bytes[i + 2], self.bytes[i + 3]])
    }

    pub fn as_bytes(&self) -> &[u8; LAYER_BYTES] {
        &self.bytes
    }

    pub fn set(&mut self, slot: usize, a: Action, force: bool) -> Result<(), Error> {
        if slot >= RESERVED_SLOT {
            return Err(Error::ReservedSlot);
        }
        if !force && self.get(slot) == Action::Fn && a != Action::Fn && self.find(|x| *x == Action::Fn).len() == 1 {
            return Err(Error::WouldRemoveLastFn { layer: self.index });
        }
        self.bytes[slot * 4..slot * 4 + 4].copy_from_slice(&a.to_bytes());
        Ok(())
    }

    /// Usable slots (0..127) whose action matches `pred`.
    pub fn find(&self, pred: impl Fn(&Action) -> bool) -> Vec<usize> {
        (0..RESERVED_SLOT).filter(|&s| pred(&self.get(s))).collect()
    }
}
