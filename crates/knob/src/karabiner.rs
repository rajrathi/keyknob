//! Writes the Mac-only key changes (`macremap`) into Karabiner-Elements as one
//! rule. Karabiner (15.1+) sends keys through a virtual keyboard that macOS
//! treats as an Apple keyboard, which is the only way a third-party keyboard
//! gets the genuine Globe key.
//!
//! Only Keyknob's own rule is ever added or removed; everything else in
//! `karabiner.json` is kept as it was.

use crate::macremap::MacRemap;
use serde::Serialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const RULE_DESCRIPTION: &str = "Keyknob: Mac key changes for the AULA F75 Pro";
const ASSET_FILE: &str = "keyknob.json";
const BACKUP_FILE: &str = "karabiner.json.keyknob-backup";
/// The F75 over Bluetooth (seen on macOS).
const BLUETOOTH_ID: (u16, u16) = (0x3554, 0xfa07);
pub const APP_PATH: &str = "/Applications/Karabiner-Elements.app";

/// The rule for `remap`; `None` when it changes nothing.
pub fn rule(remap: &MacRemap) -> Result<Option<Value>, String> {
    let ms = remap.manipulators()?;
    Ok((!ms.is_empty()).then(|| json!({ "description": RULE_DESCRIPTION, "manipulators": ms })))
}

/// The file Karabiner lists under Complex Modifications → Add predefined rule.
pub fn asset(rule: &Value) -> Value {
    json!({ "title": "Keyknob (AULA F75 Pro)", "rules": [rule] })
}

/// Any rule Keyknob wrote (all start with "Keyknob:").
fn is_ours(r: &Value) -> bool {
    r.get("description").and_then(Value::as_str).is_some_and(|d| d.starts_with("Keyknob:"))
}

fn selected_profile(cfg: &mut Value) -> Result<&mut Value, String> {
    let root = cfg.as_object_mut().ok_or("karabiner.json is not a JSON object")?;
    let profiles = root.entry("profiles").or_insert_with(|| json!([]));
    let list = profiles.as_array_mut().ok_or("karabiner.json: `profiles` is not a list")?;
    if list.is_empty() {
        list.push(json!({ "name": "Default profile", "selected": true }));
    }
    let i = list.iter().position(|p| p.get("selected").and_then(Value::as_bool) == Some(true)).unwrap_or(0);
    Ok(&mut list[i])
}

fn rules_mut(cfg: &mut Value) -> Result<&mut Vec<Value>, String> {
    let p = selected_profile(cfg)?.as_object_mut().ok_or("karabiner.json: a profile is not an object")?;
    let cm = p.entry("complex_modifications").or_insert_with(|| json!({}));
    let cm = cm.as_object_mut().ok_or("karabiner.json: `complex_modifications` is not an object")?;
    cm.entry("rules").or_insert_with(|| json!([])).as_array_mut().ok_or_else(|| "karabiner.json: `rules` is not a list".to_string())
}

/// Is Keyknob's rule in the selected profile?
pub fn has_rule(cfg: &Value) -> bool {
    let mut c = cfg.clone();
    rules_mut(&mut c).map(|r| r.iter().any(is_ours)).unwrap_or(false)
}

/// Puts `rule` at the top of the selected profile, replacing Keyknob's old one.
pub fn add_rule(cfg: &mut Value, rule: Value) -> Result<(), String> {
    let rules = rules_mut(cfg)?;
    rules.retain(|r| !is_ours(r));
    rules.insert(0, rule);
    Ok(())
}

/// Over Bluetooth the F75 reports itself as a keyboard *and* a pointing device,
/// and Karabiner leaves pointing devices alone by default, so no rule would
/// reach it. Adds a "modify events" entry for it, unless the profile already
/// has a setting for that device (the user's choice wins).
pub fn ensure_bluetooth_modified(cfg: &mut Value) -> Result<(), String> {
    let (vendor, product) = BLUETOOTH_ID;
    let p = selected_profile(cfg)?.as_object_mut().ok_or("karabiner.json: a profile is not an object")?;
    let devices = p.entry("devices").or_insert_with(|| json!([]));
    let list = devices.as_array_mut().ok_or("karabiner.json: `devices` is not a list")?;
    let known = list.iter().any(|d| {
        d.pointer("/identifiers/vendor_id").and_then(Value::as_u64) == Some(vendor as u64)
            && d.pointer("/identifiers/product_id").and_then(Value::as_u64) == Some(product as u64)
            && d.pointer("/identifiers/is_pointing_device").and_then(Value::as_bool) == Some(true)
    });
    if !known {
        list.push(json!({
            "identifiers": { "is_keyboard": true, "is_pointing_device": true, "product_id": product, "vendor_id": vendor },
            "ignore": false
        }));
    }
    Ok(())
}

/// Keyknob's rule in the selected profile, if any.
pub fn installed_rule(cfg: &Value) -> Option<Value> {
    let mut c = cfg.clone();
    rules_mut(&mut c).ok()?.iter().find(|r| is_ours(r)).cloned()
}

/// Removes Keyknob's rule from every profile. Returns whether anything changed.
pub fn remove_rule(cfg: &mut Value) -> bool {
    let mut changed = false;
    if let Some(list) = cfg.get_mut("profiles").and_then(Value::as_array_mut) {
        for p in list {
            if let Some(r) = p.pointer_mut("/complex_modifications/rules").and_then(Value::as_array_mut) {
                let before = r.len();
                r.retain(|x| !is_ours(x));
                changed |= r.len() != before;
            }
        }
    }
    changed
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct KarabinerStatus {
    /// Karabiner-Elements.app is in /Applications.
    pub app_installed: bool,
    /// `karabiner.json` exists (Karabiner has been opened at least once).
    pub config_found: bool,
    pub rule_installed: bool,
    /// The rule in Karabiner matches the saved Mac key changes.
    pub rule_current: bool,
    /// Why the status couldn't be read fully, if it couldn't.
    pub problem: Option<String>,
}

/// Karabiner's config folder, normally `~/.config/karabiner`.
pub struct Karabiner {
    pub dir: PathBuf,
}

fn write_atomic(path: &Path, body: &str) -> Result<(), String> {
    let tmp = path.with_extension("keyknob-tmp");
    std::fs::write(&tmp, body).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

impl Karabiner {
    pub fn for_home(home: &Path) -> Self {
        Karabiner { dir: home.join(".config").join("karabiner") }
    }

    pub fn config_path(&self) -> PathBuf {
        self.dir.join("karabiner.json")
    }

    fn read(&self) -> Result<Option<Value>, String> {
        let p = self.config_path();
        match std::fs::read_to_string(&p) {
            Ok(t) => serde_json::from_str(&t).map(Some).map_err(|e| {
                format!("Keyknob can't read {} ({e}). It may contain comments. Turn the rule on by hand: Karabiner-Elements Settings → Complex Modifications → Add predefined rule → Keyknob → Enable.", p.display())
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("{}: {e}", p.display())),
        }
    }

    /// `remap` = the saved Mac key changes, to tell whether Karabiner is up to date.
    pub fn status(&self, app_installed: bool, remap: &MacRemap) -> KarabinerStatus {
        let want = rule(remap).ok().flatten();
        match self.read() {
            Ok(cfg) => {
                let have = cfg.as_ref().and_then(installed_rule);
                KarabinerStatus {
                    app_installed,
                    config_found: cfg.is_some(),
                    rule_installed: have.is_some(),
                    rule_current: have == want,
                    problem: None,
                }
            }
            Err(e) => KarabinerStatus { app_installed, config_found: true, rule_installed: false, rule_current: false, problem: Some(e) },
        }
    }

    /// Makes Karabiner do exactly `remap`: writes the predefined-rule file and
    /// the rule in the selected profile, or removes both when `remap` changes
    /// nothing. Karabiner notices the change by itself.
    pub fn apply(&self, remap: &MacRemap) -> Result<(), String> {
        let Some(rule) = rule(remap)? else { return self.remove() };
        let assets = self.dir.join("assets").join("complex_modifications");
        std::fs::create_dir_all(&assets).map_err(|e| format!("{}: {e}", assets.display()))?;
        let body = serde_json::to_string_pretty(&asset(&rule)).map_err(|e| e.to_string())?;
        write_atomic(&assets.join(ASSET_FILE), &body)?;

        let mut cfg = self.read()?.unwrap_or_else(|| json!({ "profiles": [] }));
        let backup = self.dir.join(BACKUP_FILE);
        if self.config_path().exists() && !backup.exists() {
            std::fs::copy(self.config_path(), &backup).map_err(|e| format!("{}: {e}", backup.display()))?;
        }
        add_rule(&mut cfg, rule)?;
        ensure_bluetooth_modified(&mut cfg)?;
        write_atomic(&self.config_path(), &serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?)
    }

    /// Turns the rule off and removes the predefined-rule file.
    pub fn remove(&self) -> Result<(), String> {
        let _ = std::fs::remove_file(self.dir.join("assets").join("complex_modifications").join(ASSET_FILE));
        if let Some(mut cfg) = self.read()? {
            if remove_rule(&mut cfg) {
                write_atomic(&self.config_path(), &serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?)?;
            }
        }
        Ok(())
    }
}

pub fn app_installed() -> bool {
    Path::new(APP_PATH).exists()
}
