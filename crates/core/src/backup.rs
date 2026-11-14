//! Whole-board backups as JSON with hex-encoded blobs.

use crate::keyboard::{Keyboard, LAYERS};
use crate::layer::{Layer, LAYER_BYTES};
use crate::led::LED_BYTES;
use crate::transport::{FeatureTransport, Sleeper};
use crate::Error;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const FORMAT: u32 = 1;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Backup {
    pub format: u32,
    /// RFC 3339, UTC.
    pub created: String,
    /// 4 × hex of 512 bytes; "" when that layer couldn't be read.
    pub layers: Vec<String>,
    /// hex of 128 bytes; "" when it couldn't be read.
    pub led: String,
}

impl Backup {
    pub fn take<T: FeatureTransport, S: Sleeper>(kb: &mut Keyboard<T, S>) -> Result<Backup, Error> {
        let mut layers = vec![hex::encode(kb.read_layer(0)?.as_bytes())];
        for i in 1..LAYERS {
            layers.push(kb.read_layer(i).map(|l| hex::encode(l.as_bytes())).unwrap_or_default());
        }
        let led = kb.read_led().map(|l| hex::encode(l.as_bytes())).unwrap_or_default();
        Ok(Backup {
            format: FORMAT,
            created: humantime::format_rfc3339_seconds(std::time::SystemTime::now()).to_string(),
            layers,
            led,
        })
    }

    pub fn save(&self, path: &Path) -> Result<(), Error> {
        let s = serde_json::to_string_pretty(self).map_err(|e| Error::Json(e.to_string()))?;
        std::fs::write(path, s).map_err(|e| Error::Io(format!("{}: {e}", path.display())))
    }

    pub fn load(path: &Path) -> Result<Backup, Error> {
        let s = std::fs::read_to_string(path).map_err(|e| Error::Io(format!("{}: {e}", path.display())))?;
        let b: Backup = serde_json::from_str(&s).map_err(|e| Error::Json(e.to_string()))?;
        if b.format != FORMAT {
            return Err(Error::Json(format!("unsupported backup format {}", b.format)));
        }
        if b.layers.len() != LAYERS as usize {
            return Err(Error::Json(format!("expected {LAYERS} layers, found {}", b.layers.len())));
        }
        for (i, l) in b.layers.iter().enumerate() {
            if !l.is_empty() {
                b.layer(i as u8).ok_or_else(|| Error::Json(format!("layer {i} is not a valid 512-byte layer")))?;
            }
        }
        if !b.led.is_empty() && hex::decode(&b.led).map(|v| v.len()) != Ok(LED_BYTES) {
            return Err(Error::Json("LED block is not 128 bytes".into()));
        }
        Ok(b)
    }

    /// The stored layer, if present and valid.
    pub fn layer(&self, i: u8) -> Option<Layer> {
        let bytes = hex::decode(self.layers.get(i as usize)?).ok()?;
        (bytes.len() == LAYER_BYTES).then_some(())?;
        Layer::parse(i, &bytes).ok()
    }

    /// Writes every stored layer back (verified). LED settings aren't restored yet.
    pub fn restore<T: FeatureTransport, S: Sleeper>(&self, kb: &mut Keyboard<T, S>) -> Result<(), Error> {
        for i in 0..LAYERS {
            if let Some(l) = self.layer(i) {
                kb.write_layer_verified(&l)?;
            }
        }
        Ok(())
    }
}

fn is_auto_backup(name: &str) -> bool {
    name.starts_with("backup-") && name.ends_with(".keyknob.json")
}

/// Saves `<dir>/backup-<time>.keyknob.json` unless `dir` already holds one.
/// Returns the path when it wrote a new backup.
pub fn ensure_auto_backup<T: FeatureTransport, S: Sleeper>(
    kb: &mut Keyboard<T, S>,
    dir: &Path,
) -> Result<Option<std::path::PathBuf>, Error> {
    if first_auto_backup(dir).is_some() {
        return Ok(None);
    }
    std::fs::create_dir_all(dir).map_err(|e| Error::Io(format!("{}: {e}", dir.display())))?;
    let stamp = humantime::format_rfc3339_seconds(std::time::SystemTime::now()).to_string().replace(':', "-");
    let path = dir.join(format!("backup-{stamp}.keyknob.json"));
    Backup::take(kb)?.save(&path)?;
    Ok(Some(path))
}

/// The oldest automatic backup in `dir` (names sort by time).
pub fn first_auto_backup(dir: &Path) -> Option<std::path::PathBuf> {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| is_auto_backup(&e.file_name().to_string_lossy()))
        .map(|e| e.path())
        .collect();
    v.sort();
    v.into_iter().next()
}
