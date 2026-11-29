// Keyknob desktop app: Tauri glue over keyknob_core::api.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use keyknob_core::api::{self, KeyDto, SlotDto, Status};
use keyknob_core::catalog::CatalogGroup;
use keyknob_core::macros::Macro;
use keyknob_core::session::{HidConnector, Session};
use keyknob_core::transport::{HidTransport, RealSleep};
use keyknob_knob::karabiner::{Karabiner, KarabinerStatus};
use keyknob_knob::macremap::{self, KeyName, MacRemap, FROM_KEYS, TO_KEYS};
use keyknob_knob::rules::{self as knob_rules, KnobConfig};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use tauri::menu::{CheckMenuItem, Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, RunEvent, State, Wry};

type Sess = Session<HidTransport, RealSleep, HidConnector>;

/// One session; the mutex also serializes edits.
struct AppState(Arc<Mutex<Sess>>);

/// Runs keyboard I/O off the UI thread: Tauri runs plain (non-async) commands
/// on the main thread, so every read/write used to freeze the window. The
/// session mutex still keeps edits one at a time, in order.
async fn on_board<R: Send + 'static>(
    state: &AppState,
    f: impl FnOnce(&mut Sess) -> R + Send + 'static,
) -> Result<R, String> {
    let s = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || f(&mut s.lock().unwrap_or_else(|e| e.into_inner())))
        .await
        .map_err(|e| format!("internal error: {e}"))
}

/// The knob helper: live config shared with the backend thread.
struct KnobState {
    config: Arc<RwLock<KnobConfig>>,
    path: PathBuf,
    warning: Mutex<Option<String>>,
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    backend: keyknob_knob::status::BackendHandle,
}

/// The tray's "Knob actions" check item, kept in sync with the config.
struct TrayToggle(CheckMenuItem<Wry>);

#[derive(Serialize)]
struct KnobConfigDto {
    config: KnobConfig,
    warning: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct KnobStatus {
    attached: Vec<String>,
    error: Option<String>,
    needs_permission: Option<String>,
}

fn save_knob(app: &AppHandle, knob: &KnobState, config: KnobConfig) -> Result<(), String> {
    config.save(&knob.path)?;
    if let Some(t) = app.try_state::<TrayToggle>() {
        let _ = t.0.set_checked(config.enabled);
    }
    *knob.config.write().map_err(|e| e.to_string())? = config;
    *knob.warning.lock().unwrap_or_else(|e| e.into_inner()) = None;
    Ok(())
}

#[tauri::command]
fn knob_get_config(knob: State<KnobState>) -> KnobConfigDto {
    KnobConfigDto {
        config: knob.config.read().map(|c| c.clone()).unwrap_or_default(),
        warning: knob.warning.lock().unwrap_or_else(|e| e.into_inner()).clone(),
    }
}

#[tauri::command]
fn knob_set_config(app: AppHandle, knob: State<KnobState>, config: KnobConfig) -> Result<(), String> {
    save_knob(&app, &knob, config)
}

#[tauri::command]
fn knob_status(knob: State<KnobState>) -> KnobStatus {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        let s = knob.backend.status();
        KnobStatus { attached: s.attached, error: s.error, needs_permission: s.needs_permission }
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = knob;
        KnobStatus {
            attached: vec![],
            error: Some("Knob actions aren't available on this operating system yet.".into()),
            needs_permission: None,
        }
    }
}

#[tauri::command]
async fn knob_press_state(state: State<'_, AppState>) -> Result<Option<&'static str>, String> {
    on_board(&state, |s| api::knob_press_state(s)).await
}

#[tauri::command]
async fn knob_press_setup(state: State<'_, AppState>) -> Result<SlotDto, String> {
    on_board(&state, api::knob_press_setup).await?
}

#[tauri::command]
async fn knob_press_plain(state: State<'_, AppState>) -> Result<SlotDto, String> {
    on_board(&state, api::knob_press_plain).await?
}

#[tauri::command]
async fn get_macros(state: State<'_, AppState>) -> Result<api::MacrosDto, String> {
    on_board(&state, api::get_macros).await?
}

#[tauri::command]
async fn save_macros(state: State<'_, AppState>, macros: Vec<Macro>, remap: Vec<Option<usize>>) -> Result<(), String> {
    on_board(&state, move |s| api::save_macros(s, macros, remap)).await?
}

#[tauri::command]
fn macro_from_text(name: String, text: String, delay_ms: u32) -> Macro {
    Macro::from_text(&name, &text, delay_ms)
}

#[tauri::command]
async fn get_lighting(state: State<'_, AppState>) -> Result<api::LightingDto, String> {
    on_board(&state, api::get_lighting).await?
}

#[tauri::command]
async fn set_lighting(state: State<'_, AppState>, change: api::LightingChange) -> Result<api::LightingDto, String> {
    on_board(&state, move |s| api::set_lighting(s, change)).await?
}

/// "linux", "macos" or "windows": the UI words some things per OS.
/// Running apps the Knob tab can add rules for (macOS only; empty elsewhere).
#[tauri::command]
fn knob_running_apps() -> Vec<keyknob_knob::status::RunningApp> {
    #[cfg(target_os = "macos")]
    return keyknob_knob::macos::apps::running_apps();
    #[cfg(not(target_os = "macos"))]
    return vec![];
}

/// Never quit with Keyknob's own ⌘ held (the knob's app switcher).
fn release_keys() {
    #[cfg(target_os = "macos")]
    keyknob_knob::macos::release_keys();
}

#[tauri::command]
fn platform() -> &'static str {
    std::env::consts::OS
}

fn karabiner() -> Result<Karabiner, String> {
    dirs::home_dir().map(|h| Karabiner::for_home(&h)).ok_or_else(|| "can't find your home folder".to_string())
}

/// Mac-only key changes: stored on this Mac, applied through Karabiner.
struct MacKeysPath(PathBuf);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MacKeysDto {
    remap: MacRemap,
    warning: Option<String>,
    from_keys: &'static [KeyName],
    to_keys: &'static [KeyName],
    karabiner: KarabinerStatus,
}

fn mac_keys_dto(remap: MacRemap, warning: Option<String>) -> Result<MacKeysDto, String> {
    let karabiner = karabiner()?.status(keyknob_knob::karabiner::app_installed(), &remap);
    Ok(MacKeysDto { remap, warning, from_keys: FROM_KEYS, to_keys: TO_KEYS, karabiner })
}

#[tauri::command]
fn mac_keys_get(path: State<MacKeysPath>) -> Result<MacKeysDto, String> {
    let (remap, warning) = macremap::load(&path.0);
    mac_keys_dto(remap, warning)
}

/// Saves the Mac key changes and makes Karabiner do exactly them.
#[tauri::command]
fn mac_keys_save(path: State<MacKeysPath>, remap: MacRemap) -> Result<MacKeysDto, String> {
    if !cfg!(target_os = "macos") {
        return Err("Mac key changes are made in Keyknob on the Mac: they're stored there, not in the keyboard.".into());
    }
    remap.pairs()?;
    remap.save(&path.0)?;
    karabiner()?.apply(&remap)?;
    mac_keys_dto(remap, None)
}

/// Opens one of a fixed set of pages or settings panes (never an arbitrary URL).
#[tauri::command]
fn open_link(which: String) -> Result<(), String> {
    let target = match which.as_str() {
        "karabiner-download" => "https://karabiner-elements.pqrs.org/",
        "accessibility" => "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility",
        "input-monitoring" => "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent",
        "keyboard-settings" => "x-apple.systempreferences:com.apple.Keyboard-Settings.extension",
        "karabiner-app" => "/Applications/Karabiner-Elements.app",
        _ => return Err(format!("unknown link `{which}`")),
    };
    let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    std::process::Command::new(opener).arg(target).spawn().map(|_| ()).map_err(|e| format!("{opener}: {e}"))
}

/// macOS: shows the system's Accessibility / Input Monitoring prompts.
#[tauri::command]
fn request_permissions() {
    #[cfg(target_os = "macos")]
    keyknob_knob::macos::request_permissions();
}

/// Shows the window, creating it again if it was closed.
fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.set_focus();
        return;
    }
    let built = tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::default())
        .title("Keyknob")
        .inner_size(1280.0, 620.0)
        .min_inner_size(1100.0, 560.0)
        .build();
    if let Err(e) = built {
        eprintln!("Keyknob: couldn't open the window: {e}");
    }
}

fn real_sleep() -> RealSleep {
    RealSleep
}

#[tauri::command]
async fn connect(state: State<'_, AppState>) -> Result<Status, String> {
    on_board(&state, api::connect).await
}

#[tauri::command]
async fn poll(state: State<'_, AppState>) -> Result<Status, String> {
    on_board(&state, api::poll).await
}

#[tauri::command]
fn get_layout() -> Vec<KeyDto> {
    api::get_layout()
}

#[tauri::command]
fn get_catalog() -> Vec<CatalogGroup> {
    api::get_catalog()
}

#[tauri::command]
async fn get_layer(state: State<'_, AppState>, layer: u8) -> Result<Vec<SlotDto>, String> {
    on_board(&state, move |s| api::get_layer(s, layer)).await?
}

#[tauri::command]
async fn get_factory_layer(state: State<'_, AppState>, layer: u8) -> Result<Vec<SlotDto>, String> {
    on_board(&state, move |s| api::get_factory_layer(s, layer)).await?
}

#[tauri::command]
async fn set_key(state: State<'_, AppState>, layer: u8, slot: usize, spec: String, force: bool) -> Result<SlotDto, String> {
    on_board(&state, move |s| api::set_key(s, layer, slot, &spec, force)).await?
}

#[tauri::command]
async fn backup_to(state: State<'_, AppState>, path: String) -> Result<(), String> {
    on_board(&state, move |s| api::backup_to(s, &path)).await?
}

#[tauri::command]
async fn restore_from(state: State<'_, AppState>, path: String) -> Result<(), String> {
    on_board(&state, move |s| api::restore_from(s, &path)).await?
}

fn main() {
    // WebKitGTK's DMA-BUF renderer crashes on NVIDIA + Wayland when the
    // display setup changes (screens sleeping/waking): "Error 71 (Protocol
    // error) dispatching to Wayland display". Must run before any thread starts.
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
    let backup_dir = dirs::data_dir().unwrap_or_else(|| ".".into()).join("keyknob");
    let config_dir = dirs::config_dir().unwrap_or_else(|| ".".into()).join("keyknob");
    let knob_path = config_dir.join("knob.json");
    let (knob_config, warning) = knob_rules::load(&knob_path);
    let enabled = knob_config.enabled;
    let config = Arc::new(RwLock::new(knob_config));
    let knob = KnobState {
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        backend: keyknob_knob::spawn_backend(config.clone()),
        config,
        path: knob_path,
        warning: Mutex::new(warning),
    };
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState(Arc::new(Mutex::new(Session::new(HidConnector, real_sleep, backup_dir)))))
        .manage(knob)
        .manage(MacKeysPath(config_dir.join("mac-keys.json")))
        .setup(move |app| {
            let open = MenuItem::with_id(app, "open", "Open Keyknob", true, None::<&str>)?;
            let toggle = CheckMenuItem::with_id(app, "knob", "Knob actions", true, enabled, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit Keyknob", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &toggle, &quit])?;
            let mut tray = TrayIconBuilder::with_id("main").tooltip("Keyknob").menu(&menu);
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.on_menu_event(|app, ev| match ev.id().as_ref() {
                "open" => show_main(app),
                "knob" => {
                    let knob = app.state::<KnobState>();
                    let mut c = knob.config.read().map(|c| c.clone()).unwrap_or_default();
                    c.enabled = !c.enabled;
                    let _ = save_knob(app, &knob, c);
                }
                "quit" => {
                    release_keys();
                    app.exit(0)
                }
                _ => {}
            })
            .build(app)?;
            app.manage(TrayToggle(toggle));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            connect,
            poll,
            get_layout,
            get_catalog,
            get_layer,
            get_factory_layer,
            set_key,
            backup_to,
            restore_from,
            knob_get_config,
            knob_set_config,
            knob_status,
            knob_press_state,
            knob_press_setup,
            knob_press_plain,
            knob_running_apps,
            get_macros,
            save_macros,
            macro_from_text,
            get_lighting,
            set_lighting,
            platform,
            mac_keys_get,
            mac_keys_save,
            open_link,
            request_permissions
        ])
        .build(tauri::generate_context!())
        .expect("error while building Keyknob")
        .run(|_app, event| match event {
            // Closing the window destroys it (hiding a WebKitGTK window on
            // Wayland + NVIDIA drops the compositor connection); Keyknob and
            // the knob keep running in the tray. Only "Quit" (exit code set) exits.
            RunEvent::ExitRequested { api, code, .. } if code.is_none() => api.prevent_exit(),
            // macOS: clicking the Dock icon brings the window back
            #[cfg(target_os = "macos")]
            RunEvent::Reopen { .. } => show_main(_app),
            RunEvent::Exit => release_keys(),
            _ => {}
        });
}
