//! What the desktop app's commands do, without Tauri: JSON-friendly DTOs and
//! functions over a `Session`. Errors are the user-facing `Error` text.

use crate::catalog::{catalog, CatalogGroup};
use crate::layer::{Layer, SLOTS};
use crate::layout::keys;
use crate::session::{Connector, Session, UI_LAYERS};
use crate::transport::{FeatureTransport, Sleeper};
use crate::Error;
use serde::Serialize;
use std::path::Path;

/// Prefix on an error the UI can override with "Do it anyway".
pub const NEEDS_FORCE: &str = "NEEDS_FORCE:";

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub connected: bool,
    pub message: Option<String>,
    pub backup_path: Option<String>,
}

#[derive(Serialize, Debug)]
pub struct KeyDto {
    pub slot: usize,
    pub label: &'static str,
    pub x: f32,
    pub y: f32,
    pub w: f32,
}

#[derive(Serialize, Debug)]
pub struct SlotDto {
    pub slot: usize,
    pub hex: String,
    pub label: String,
}

fn err(e: Error) -> String {
    match e {
        Error::WouldRemoveLastFn { .. } => format!("{NEEDS_FORCE}{e}"),
        e => e.to_string(),
    }
}

fn slot_dto(l: &Layer, slot: usize) -> SlotDto {
    let a = l.get(slot);
    SlotDto { slot, hex: hex::encode(a.to_bytes()), label: a.describe() }
}

fn layer_dtos(l: &Layer) -> Vec<SlotDto> {
    (0..SLOTS - 1).map(|s| slot_dto(l, s)).collect()
}

fn check_ui_layer(layer: u8) -> Result<(), String> {
    if layer >= UI_LAYERS {
        return Err(format!("layer {layer} is not shown in the app"));
    }
    Ok(())
}

fn status(r: Result<Option<std::path::PathBuf>, Error>) -> Status {
    match r {
        Ok(made) => Status { connected: true, message: None, backup_path: made.map(|p| p.display().to_string()) },
        Err(e) => Status { connected: false, message: Some(e.to_string()), backup_path: None },
    }
}

pub fn connect<T: FeatureTransport, S: Sleeper, C: Connector<T>>(s: &mut Session<T, S, C>) -> Status {
    status(s.connect())
}

/// Periodic check: notices an unplugged cable and reconnects when it's back.
pub fn poll<T: FeatureTransport, S: Sleeper, C: Connector<T>>(s: &mut Session<T, S, C>) -> Status {
    status(s.poll())
}

pub fn get_layout() -> Vec<KeyDto> {
    keys().iter().map(|k| KeyDto { slot: k.slot, label: k.label, x: k.x, y: k.y, w: k.w }).collect()
}

pub fn get_catalog() -> Vec<CatalogGroup> {
    catalog()
}

pub fn get_layer<T: FeatureTransport, S: Sleeper, C: Connector<T>>(
    s: &Session<T, S, C>,
    layer: u8,
) -> Result<Vec<SlotDto>, String> {
    check_ui_layer(layer)?;
    s.layer(layer).map(layer_dtos).ok_or_else(|| err(Error::NotConnected))
}

pub fn get_factory_layer<T: FeatureTransport, S: Sleeper, C: Connector<T>>(
    s: &Session<T, S, C>,
    layer: u8,
) -> Result<Vec<SlotDto>, String> {
    check_ui_layer(layer)?;
    s.factory_layer(layer).map(|l| layer_dtos(&l)).ok_or_else(|| "no first backup yet".to_string())
}

pub fn set_key<T: FeatureTransport, S: Sleeper, C: Connector<T>>(
    s: &mut Session<T, S, C>,
    layer: u8,
    slot: usize,
    spec: &str,
    force: bool,
) -> Result<SlotDto, String> {
    s.set_key(layer, slot, spec, force).map_err(err)?;
    Ok(slot_dto(s.layer(layer).expect("cached after set_key"), slot))
}

pub fn backup_to<T: FeatureTransport, S: Sleeper, C: Connector<T>>(s: &mut Session<T, S, C>, path: &str) -> Result<(), String> {
    s.backup_to(Path::new(path)).map_err(err)
}

pub fn restore_from<T: FeatureTransport, S: Sleeper, C: Connector<T>>(s: &mut Session<T, S, C>, path: &str) -> Result<(), String> {
    s.restore_from(Path::new(path)).map_err(err)
}

/// Factory knob-press code (firmware "knob/mode key": sends Mute).
pub const KNOB_PLAIN_SPEC: &str = "raw:0700001d";
/// What Keyknob writes so the helper can see the press.
pub const KNOB_F15_SPEC: &str = "key:f15";

/// `"f15"` when Keyknob handles the press, `"plain"` for the factory
/// behaviour, `"other"` for anything else; `None` when not connected.
pub fn knob_press_state<T: FeatureTransport, S: Sleeper, C: Connector<T>>(s: &Session<T, S, C>) -> Option<&'static str> {
    let a = s.layer(0)?.get(crate::layout::KNOB_SLOT);
    Some(if a == crate::action::Action::parse(KNOB_F15_SPEC).ok()? {
        "f15"
    } else if a == crate::action::Action::parse(KNOB_PLAIN_SPEC).ok()? {
        "plain"
    } else {
        "other"
    })
}

pub fn knob_press_setup<T: FeatureTransport, S: Sleeper, C: Connector<T>>(s: &mut Session<T, S, C>) -> Result<SlotDto, String> {
    set_key(s, 0, crate::layout::KNOB_SLOT, KNOB_F15_SPEC, false)
}

pub fn knob_press_plain<T: FeatureTransport, S: Sleeper, C: Connector<T>>(s: &mut Session<T, S, C>) -> Result<SlotDto, String> {
    set_key(s, 0, crate::layout::KNOB_SLOT, KNOB_PLAIN_SPEC, false)
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MacrosDto {
    pub macros: Vec<crate::macros::Macro>,
    pub bytes_used: usize,
    pub capacity: usize,
}

pub fn get_macros<T: FeatureTransport, S: Sleeper, C: Connector<T>>(s: &mut Session<T, S, C>) -> Result<MacrosDto, String> {
    let bank = s.macro_bank().map_err(err)?;
    let macros = crate::macros::parse_bank(&bank);
    let bytes_used = if macros.is_empty() { 0 } else { macros.len() * 4 + macros.iter().map(|m| m.byte_len()).sum::<usize>() };
    Ok(MacrosDto { macros, bytes_used, capacity: crate::macros::MAX_BANK })
}

/// `remap[old_index]` = new index, or `None` when that macro was deleted.
pub fn save_macros<T: FeatureTransport, S: Sleeper, C: Connector<T>>(
    s: &mut Session<T, S, C>,
    macros: Vec<crate::macros::Macro>,
    remap: Vec<Option<usize>>,
) -> Result<(), String> {
    s.save_macros(&macros, &remap).map_err(err)
}

#[derive(Serialize, Debug)]
pub struct EffectDto {
    pub id: u8,
    pub name: &'static str,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LightingDto {
    pub effect: u8,
    /// Settings of the current effect (none for "Off").
    pub settings: Option<crate::led::EffectSettings>,
    /// `None` = never sleeps.
    pub sleep_seconds: Option<u32>,
    pub effects: Vec<EffectDto>,
    pub sleep_choices: Vec<u32>,
}

#[derive(serde::Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LightingChange {
    pub effect: u8,
    pub settings: Option<crate::led::EffectSettings>,
    /// `None` = never sleeps.
    pub sleep_seconds: Option<u32>,
}

fn lighting_dto(b: &crate::led::LedBlock) -> LightingDto {
    LightingDto {
        effect: b.effect(),
        settings: b.effect_settings(b.effect()),
        sleep_seconds: b.sleep_seconds(),
        effects: crate::led::effects().into_iter().map(|(id, name)| EffectDto { id, name }).collect(),
        sleep_choices: crate::led::SLEEP_CHOICES.to_vec(),
    }
}

pub fn get_lighting<T: FeatureTransport, S: Sleeper, C: Connector<T>>(s: &mut Session<T, S, C>) -> Result<LightingDto, String> {
    s.read_led().map(|b| lighting_dto(&b)).map_err(err)
}

pub fn set_lighting<T: FeatureTransport, S: Sleeper, C: Connector<T>>(
    s: &mut Session<T, S, C>,
    change: LightingChange,
) -> Result<LightingDto, String> {
    let mut b = s.read_led().map_err(err)?;
    b.set_effect(change.effect).map_err(err)?;
    if let Some(st) = change.settings {
        if change.effect != 0 {
            b.set_effect_settings(change.effect, st).map_err(err)?;
        }
    }
    b.set_sleep_seconds(change.sleep_seconds).map_err(err)?;
    s.write_led(&b).map_err(err)?;
    Ok(lighting_dto(&b))
}

/// Which keys are Globe (F16) and Fn on the Base layer; `None` when not connected.
pub fn globe_state<T: FeatureTransport, S: Sleeper, C: Connector<T>>(s: &Session<T, S, C>) -> Option<crate::globe::GlobeState> {
    s.layer(0).map(crate::globe::state)
}

fn run_writes<T: FeatureTransport, S: Sleeper, C: Connector<T>>(
    s: &mut Session<T, S, C>,
    writes: &[crate::globe::Write],
) -> Result<crate::globe::GlobeState, String> {
    for w in writes {
        s.set_action(w.layer, w.slot, w.action, false).map_err(err)?;
    }
    globe_state(s).ok_or_else(|| err(Error::NotConnected))
}

/// Makes `globe` send F16 (Globe via Keyknob's Karabiner rule); `fn_to` is
/// where the firmware Fn goes when `globe` is the Fn key.
pub fn globe_setup<T: FeatureTransport, S: Sleeper, C: Connector<T>>(
    s: &mut Session<T, S, C>,
    globe: usize,
    fn_to: Option<usize>,
) -> Result<crate::globe::GlobeState, String> {
    let (l0, l1) = match (s.layer(0), s.layer(1)) {
        (Some(a), Some(b)) => (a.clone(), b.clone()),
        _ => return Err(err(Error::NotConnected)),
    };
    let writes = crate::globe::plan_setup(&l0, &l1, globe, fn_to).map_err(err)?;
    run_writes(s, &writes)
}

/// Puts the keys Globe setup changed back to how Keyknob first found them.
pub fn globe_undo<T: FeatureTransport, S: Sleeper, C: Connector<T>>(
    s: &mut Session<T, S, C>,
) -> Result<crate::globe::GlobeState, String> {
    let (l0, l1) = match (s.layer(0), s.layer(1)) {
        (Some(a), Some(b)) => (a.clone(), b.clone()),
        _ => return Err(err(Error::NotConnected)),
    };
    let (f0, f1) = match (s.factory_layer(0), s.factory_layer(1)) {
        (Some(a), Some(b)) => (a, b),
        _ => return Err("Keyknob has no first backup of this keyboard, so it can't tell what these keys were. Set them back on the Base and Fn tabs.".into()),
    };
    run_writes(s, &crate::globe::plan_undo(&l0, &l1, &f0, &f1))
}
