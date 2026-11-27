//! A connection to the board for long-running front ends (the desktop app):
//! cached Base/Fn layers, safe single-key edits, backups, reconnects.

use crate::action::Action;
use crate::backup::{ensure_auto_backup, first_auto_backup, Backup};
use crate::keyboard::Keyboard;
use crate::macros::{encode_bank, Macro, MAX_BANK};
use crate::layer::SLOTS;
use crate::layer::Layer;
use crate::transport::{FeatureTransport, HidTransport, Sleeper};
use crate::Error;
use std::path::{Path, PathBuf};

pub trait Connector<T: FeatureTransport> {
    fn connect(&mut self) -> Result<T, Error>;
}

pub struct HidConnector;

impl Connector<HidTransport> for HidConnector {
    fn connect(&mut self) -> Result<HidTransport, Error> {
        HidTransport::open()
    }
}

const CMD_MACRO: u8 = 0x05;

/// Layers the UI shows: 0 = Base, 1 = Fn.
pub const UI_LAYERS: u8 = 2;

pub struct Session<T: FeatureTransport, S: Sleeper, C: Connector<T>> {
    kb: Option<Keyboard<T, S>>,
    layers: [Option<Layer>; UI_LAYERS as usize],
    backup_dir: PathBuf,
    connector: C,
    make_sleeper: fn() -> S,
}

fn is_link_error(e: &Error) -> bool {
    matches!(e, Error::Hid(_) | Error::NotConnected | Error::PermissionDenied(_) | Error::MacInputMonitoring(_) | Error::DeviceBusy(_))
}

impl<T: FeatureTransport, S: Sleeper, C: Connector<T>> Session<T, S, C> {
    pub fn new(connector: C, make_sleeper: fn() -> S, backup_dir: PathBuf) -> Self {
        Session { kb: None, layers: [None, None], backup_dir, connector, make_sleeper }
    }

    /// Connects, reads Base and Fn, and makes the first automatic backup if
    /// none exists yet (returning its path).
    pub fn connect(&mut self) -> Result<Option<PathBuf>, Error> {
        self.disconnect();
        let t = self.connector.connect()?;
        let mut kb = Keyboard::new(t, (self.make_sleeper)());
        for i in 0..UI_LAYERS {
            self.layers[i as usize] = Some(kb.read_layer(i)?);
        }
        let made = ensure_auto_backup(&mut kb, &self.backup_dir)?;
        self.kb = Some(kb);
        Ok(made)
    }

    pub fn is_connected(&self) -> bool {
        self.kb.is_some()
    }

    pub fn layer(&self, i: u8) -> Option<&Layer> {
        self.layers.get(i as usize)?.as_ref()
    }

    fn disconnect(&mut self) {
        self.kb = None;
        self.layers = [None, None];
    }

    /// Runs `f` on the keyboard; a link error drops the connection.
    fn with_kb<R>(&mut self, f: impl FnOnce(&mut Keyboard<T, S>) -> Result<R, Error>) -> Result<R, Error> {
        let kb = self.kb.as_mut().ok_or(Error::NotConnected)?;
        let r = f(kb);
        if let Err(e) = &r {
            if is_link_error(e) {
                self.disconnect();
            }
        }
        r
    }

    /// Call every few seconds: drops the connection when the cable is pulled,
    /// and reconnects when the board is back. Returns a new backup's path if
    /// reconnecting made one.
    pub fn poll(&mut self) -> Result<Option<PathBuf>, Error> {
        let present = match self.kb.as_mut() {
            None => return self.connect(),
            Some(kb) => kb.t_mut().still_present(),
        };
        if present {
            Ok(None)
        } else {
            self.disconnect();
            Err(Error::NotConnected)
        }
    }

    #[doc(hidden)]
    pub fn transport_mut(&mut self) -> Option<&mut T> {
        self.kb.as_mut().map(|kb| kb.t_mut())
    }

    pub fn set_key(&mut self, layer: u8, slot: usize, spec: &str, force: bool) -> Result<Action, Error> {
        if layer >= UI_LAYERS {
            return Err(Error::BadLayer(format!("layer {layer} is not editable here")));
        }
        self.set_action(layer, slot, Action::parse(spec)?, force)
    }

    pub fn set_action(&mut self, layer: u8, slot: usize, action: Action, force: bool) -> Result<Action, Error> {
        if layer >= UI_LAYERS {
            return Err(Error::BadLayer(format!("layer {layer} is not editable here")));
        }
        let l = self.with_kb(|kb| {
            let mut l = kb.read_layer(layer)?;
            l.set(slot, action, force)?;
            kb.write_layer_verified(&l)?;
            Ok(l)
        })?;
        let stored = l.get(slot);
        self.layers[layer as usize] = Some(l);
        Ok(stored)
    }

    pub fn read_led(&mut self) -> Result<crate::led::LedBlock, Error> {
        self.with_kb(|kb| kb.read_led())
    }

    pub fn write_led(&mut self, b: &crate::led::LedBlock) -> Result<(), Error> {
        self.with_kb(|kb| kb.write_led_verified(b))
    }

    /// The raw macro bank (MAX_BANK bytes).
    pub fn macro_bank(&mut self) -> Result<Vec<u8>, Error> {
        self.with_kb(|kb| kb.read_long(CMD_MACRO, 0, MAX_BANK))
    }

    /// Re-points keys on the Base/Fn layers at moved macros (`remap[old] =
    /// Some(new)`, `None` = deleted → key disabled), then writes the bank and
    /// reads it back. Keys go first, like the vendor driver.
    pub fn save_macros(&mut self, macros: &[Macro], remap: &[Option<usize>]) -> Result<(), Error> {
        let bank = encode_bank(macros)?;
        if !remap.is_empty() {
            for layer in 0..UI_LAYERS {
                self.remap_macro_keys(layer, remap)?;
            }
        }
        self.with_kb(|kb| {
            kb.write(CMD_MACRO, 0, &bank)?;
            if kb.read_long(CMD_MACRO, 0, bank.len())? != bank {
                return Err(Error::BadReply("the macros didn't read back as written; try saving again".into()));
            }
            Ok(())
        })
    }

    fn remap_macro_keys(&mut self, layer: u8, remap: &[Option<usize>]) -> Result<(), Error> {
        let l = self.with_kb(|kb| {
            let mut l = kb.read_layer(layer)?;
            let mut changed = false;
            for slot in 0..SLOTS - 1 {
                if let Action::Macro { mode, count, index } = l.get(slot) {
                    if let Some(target) = remap.get(index as usize) {
                        let new = match target {
                            Some(n) => Action::Macro { mode, count, index: *n as u8 },
                            None => Action::Disabled,
                        };
                        if new != l.get(slot) {
                            l.set(slot, new, true)?;
                            changed = true;
                        }
                    }
                }
            }
            if changed {
                kb.write_layer_verified(&l)?;
            }
            Ok(l)
        })?;
        self.layers[layer as usize] = Some(l);
        Ok(())
    }

    pub fn backup_to(&mut self, path: &Path) -> Result<(), Error> {
        let b = self.with_kb(|kb| Backup::take(kb))?;
        b.save(path)
    }

    pub fn restore_from(&mut self, path: &Path) -> Result<(), Error> {
        let b = Backup::load(path)?;
        let layers = self.with_kb(|kb| {
            b.restore(kb)?;
            (0..UI_LAYERS).map(|i| kb.read_layer(i)).collect::<Result<Vec<_>, _>>()
        })?;
        for (i, l) in layers.into_iter().enumerate() {
            self.layers[i] = Some(l);
        }
        Ok(())
    }

    /// The layer as stored in the first automatic backup (the board as Keyknob first found it).
    pub fn factory_layer(&self, layer: u8) -> Option<Layer> {
        Backup::load(&first_auto_backup(&self.backup_dir)?).ok()?.layer(layer)
    }

    /// What `slot` held in the first automatic backup.
    pub fn factory_slot(&self, layer: u8, slot: usize) -> Option<Action> {
        Some(self.factory_layer(layer)?.get(slot))
    }
}
