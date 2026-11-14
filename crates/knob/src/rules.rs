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
    /// `"*"` for every app (per-app rules come in Plan 3b).
    pub app: String,
    #[serde(default)]
    pub mods: Mods,
    pub left: KnobAction,
    pub right: KnobAction,
    pub press: KnobAction,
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
                left: KnobAction::Native,
                right: KnobAction::Native,
                press: KnobAction::Native,
            }],
        }
    }
}

impl Rule {
    fn action(&self, ev: KnobEvent) -> &KnobAction {
        match ev {
            KnobEvent::Left => &self.left,
            KnobEvent::Right => &self.right,
            KnobEvent::Press => &self.press,
        }
    }
}

impl KnobConfig {
    /// Exact modifier match first, then the no-modifier rule, else Native.
    pub fn resolve(&self, mods: Mods, ev: KnobEvent) -> KnobAction {
        let global = |m: Mods| self.rules.iter().find(|r| r.app == "*" && r.mods == m);
        global(mods)
            .or_else(|| global(Mods::default()))
            .map(|r| r.action(ev).clone())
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
