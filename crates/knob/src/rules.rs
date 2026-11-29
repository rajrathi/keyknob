//! Which action runs for a knob event, given the held modifiers.

use crate::action::KnobAction;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const FORMAT: u32 = 1;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KnobEvent {
    Left,
    Right,
    Press,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Mods {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub win: bool,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Rule {
    /// `"*"` for every app, else an app id (macOS bundle id).
    pub app: String,
    #[serde(default)]
    pub mods: Mods,
    /// A missing cell is blank: the lookup goes on to the next rule
    /// (an app's blank cells follow "All apps").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<KnobAction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right: Option<KnobAction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub press: Option<KnobAction>,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct KnobConfig {
    pub format: u32,
    pub enabled: bool,
    pub rules: Vec<Rule>,
}

impl Default for KnobConfig {
    fn default() -> Self {
        KnobConfig {
            format: FORMAT,
            enabled: true,
            rules: vec![Rule {
                app: "*".into(),
                mods: Mods::default(),
                left: Some(KnobAction::Native),
                right: Some(KnobAction::Native),
                press: Some(KnobAction::Native),
            }],
        }
    }
}

impl Rule {
    fn action(&self, ev: KnobEvent) -> Option<&KnobAction> {
        match ev {
            KnobEvent::Left => self.left.as_ref(),
            KnobEvent::Right => self.right.as_ref(),
            KnobEvent::Press => self.press.as_ref(),
        }
    }
}

impl KnobConfig {
    /// Per cell, first hit wins: this app + these mods, All apps + these mods,
    /// this app + no mods, All apps + no mods, else Native. `app` = `""` when
    /// the frontmost app is unknown (only All-apps rules apply).
    pub fn resolve(&self, app: &str, mods: Mods, ev: KnobEvent) -> KnobAction {
        let per_app = !app.is_empty() && app != "*";
        let none = Mods::default();
        [(app, mods), ("*", mods), (app, none), ("*", none)]
            .into_iter()
            .filter(|(a, _)| *a == "*" || per_app)
            .find_map(|(a, m)| self.rules.iter().find(|r| r.app == a && r.mods == m).and_then(|r| r.action(ev)))
            .cloned()
            .unwrap_or(KnobAction::Native)
    }

    /// Writes atomically (temp file + rename).
    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let tmp = path.with_extension("json.tmp");
        let body = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, body).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// Loads the config. A missing file is normal (defaults, no warning); a broken
/// one gives defaults plus a warning saying why.
pub fn load(path: &Path) -> (KnobConfig, Option<String>) {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (KnobConfig::default(), None),
        Err(e) => return (KnobConfig::default(), Some(format!("knob.json: {e}; using the default knob settings"))),
    };
    match serde_json::from_str::<KnobConfig>(&text) {
        Ok(c) if c.format == FORMAT => (c, None),
        Ok(c) => (
            KnobConfig::default(),
            Some(format!("knob.json: unsupported format {}; using the default knob settings", c.format)),
        ),
        Err(e) => (KnobConfig::default(), Some(format!("knob.json: {e}; using the default knob settings"))),
    }
}
