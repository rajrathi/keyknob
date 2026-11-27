//! The Karabiner-Elements rule that turns the F75's F16 into a real fn/Globe
//! key on macOS. Karabiner (15.1+) sends keys through a virtual keyboard that
//! macOS treats as an Apple keyboard, which is the only way a third-party
//! keyboard gets the genuine Globe key.
//!
//! Only Keyknob's own rule is ever added or removed; everything else in
//! `karabiner.json` is kept as it was.

use crate::hub::KNOWN_IDS;
use serde::Serialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const RULE_DESCRIPTION: &str = "Keyknob: F16 on the AULA F75 Pro is the Globe (fn) key";
const ASSET_FILE: &str = "keyknob.json";
const BACKUP_FILE: &str = "karabiner.json.keyknob-backup";
pub const APP_PATH: &str = "/Applications/Karabiner-Elements.app";

pub fn rule() -> Value {
    let ids: Vec<Value> = KNOWN_IDS
        .iter()
        .map(|(v, p)| json!({ "vendor_id": v, "product_id": p }))
        .collect();
    json!({
        "description": RULE_DESCRIPTION,
        "manipulators": [{
            "type": "basic",
            "from": { "key_code": "f16", "modifiers": { "optional": ["any"] } },
            "to": [{ "key_code": "fn" }],
            "conditions": [{ "type": "device_if", "identifiers": ids }]
        }]
    })
}

/// The file Karabiner lists under Complex Modifications → Add predefined rule.
pub fn asset() -> Value {
    json!({ "title": "Keyknob (AULA F75 Pro)", "rules": [rule()] })
}

fn is_ours(r: &Value) -> bool {
    r.get("description").and_then(Value::as_str) == Some(RULE_DESCRIPTION)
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

/// Adds (or refreshes) Keyknob's rule at the top of the selected profile.
pub fn add_rule(cfg: &mut Value) -> Result<(), String> {
    let rules = rules_mut(cfg)?;
    rules.retain(|r| !is_ours(r));
    rules.insert(0, rule());
    Ok(())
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

    pub fn status(&self, app_installed: bool) -> KarabinerStatus {
        match self.read() {
            Ok(cfg) => KarabinerStatus {
                app_installed,
                config_found: cfg.is_some(),
                rule_installed: cfg.as_ref().is_some_and(has_rule),
                problem: None,
            },
            Err(e) => KarabinerStatus { app_installed, config_found: true, rule_installed: false, problem: Some(e) },
        }
    }

    /// Drops the predefined-rule file and turns the rule on in the selected
    /// profile. Karabiner notices the change by itself.
    pub fn install(&self) -> Result<(), String> {
        let assets = self.dir.join("assets").join("complex_modifications");
        std::fs::create_dir_all(&assets).map_err(|e| format!("{}: {e}", assets.display()))?;
        let body = serde_json::to_string_pretty(&asset()).map_err(|e| e.to_string())?;
        write_atomic(&assets.join(ASSET_FILE), &body)?;

        let mut cfg = self.read()?.unwrap_or_else(|| json!({ "profiles": [] }));
        let backup = self.dir.join(BACKUP_FILE);
        if self.config_path().exists() && !backup.exists() {
            std::fs::copy(self.config_path(), &backup).map_err(|e| format!("{}: {e}", backup.display()))?;
        }
        add_rule(&mut cfg)?;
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
