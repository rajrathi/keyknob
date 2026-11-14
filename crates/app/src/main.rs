// Keyknob desktop app: Tauri glue over keyknob_core::api.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use keyknob_core::api::{self, KeyDto, SlotDto, Status};
use keyknob_core::catalog::CatalogGroup;
use keyknob_core::macros::Macro;
use keyknob_core::session::{HidConnector, Session};
use keyknob_core::transport::{HidTransport, RealSleep};
use keyknob_knob::rules::{self as knob_rules, KnobConfig};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, RwLock};
use tauri::menu::{CheckMenuItem, Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, RunEvent, State, Wry};

type Sess = Session<HidTransport, RealSleep, HidConnector>;

/// One session; the mutex also serializes edits.
struct AppState(Mutex<Sess>);

impl AppState {
    fn lock(&self) -> MutexGuard<'_, Sess> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The knob helper: live config shared with the backend thread.
struct KnobState {
    config: Arc<RwLock<KnobConfig>>,
    path: PathBuf,
    warning: Mutex<Option<String>>,
    #[cfg(target_os = "linux")]
    backend: keyknob_knob::linux::BackendHandle,
}

/// The tray's "Knob actions" check item, kept in sync with the config.
struct TrayToggle(CheckMenuItem<Wry>);

#[derive(Serialize)]
struct KnobConfigDto {
    config: KnobConfig,
    warning: Option<String>,
}

#[derive(Serialize)]
struct KnobStatus {
    attached: Vec<String>,
    error: Option<String>,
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
    #[cfg(target_os = "linux")]
    {
        let s = knob.backend.status();
        KnobStatus { attached: s.attached, error: s.error }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = knob;
        KnobStatus { attached: vec![], error: Some("Knob actions aren't available on this operating system yet.".into()) }
    }
}

#[tauri::command]
fn knob_press_state(state: State<AppState>) -> Option<&'static str> {
    api::knob_press_state(&state.lock())
}

#[tauri::command]
fn knob_press_setup(state: State<AppState>) -> Result<SlotDto, String> {
    api::knob_press_setup(&mut state.lock())
}

#[tauri::command]
fn knob_press_plain(state: State<AppState>) -> Result<SlotDto, String> {
    api::knob_press_plain(&mut state.lock())
}

#[tauri::command]
fn get_macros(state: State<AppState>) -> Result<api::MacrosDto, String> {
    api::get_macros(&mut state.lock())
}

#[tauri::command]
fn save_macros(state: State<AppState>, macros: Vec<Macro>, remap: Vec<Option<usize>>) -> Result<(), String> {
    api::save_macros(&mut state.lock(), macros, remap)
}

#[tauri::command]
fn macro_from_text(name: String, text: String, delay_ms: u32) -> Macro {
    Macro::from_text(&name, &text, delay_ms)
}

#[tauri::command]
fn get_lighting(state: State<AppState>) -> Result<api::LightingDto, String> {
    api::get_lighting(&mut state.lock())
}

#[tauri::command]
fn set_lighting(state: State<AppState>, change: api::LightingChange) -> Result<api::LightingDto, String> {
    api::set_lighting(&mut state.lock(), change)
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
fn connect(state: State<AppState>) -> Status {
    api::connect(&mut state.lock())
}

#[tauri::command]
fn poll(state: State<AppState>) -> Status {
    api::poll(&mut state.lock())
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
fn get_layer(state: State<AppState>, layer: u8) -> Result<Vec<SlotDto>, String> {
    api::get_layer(&state.lock(), layer)
}

#[tauri::command]
fn get_factory_layer(state: State<AppState>, layer: u8) -> Result<Vec<SlotDto>, String> {
    api::get_factory_layer(&state.lock(), layer)
}

#[tauri::command]
fn set_key(state: State<AppState>, layer: u8, slot: usize, spec: String, force: bool) -> Result<SlotDto, String> {
    api::set_key(&mut state.lock(), layer, slot, &spec, force)
}

#[tauri::command]
fn backup_to(state: State<AppState>, path: String) -> Result<(), String> {
    api::backup_to(&mut state.lock(), &path)
}

#[tauri::command]
fn restore_from(state: State<AppState>, path: String) -> Result<(), String> {
    api::restore_from(&mut state.lock(), &path)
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
    let knob_path = dirs::config_dir().unwrap_or_else(|| ".".into()).join("keyknob").join("knob.json");
    let (knob_config, warning) = knob_rules::load(&knob_path);
    let enabled = knob_config.enabled;
    let config = Arc::new(RwLock::new(knob_config));
    let knob = KnobState {
        #[cfg(target_os = "linux")]
        backend: keyknob_knob::linux::spawn(config.clone()),
        config,
        path: knob_path,
        warning: Mutex::new(warning),
    };
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState(Mutex::new(Session::new(HidConnector, real_sleep, backup_dir))))
        .manage(knob)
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
                "quit" => app.exit(0),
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
            get_macros,
            save_macros,
            macro_from_text,
            get_lighting,
            set_lighting
        ])
        .build(tauri::generate_context!())
        .expect("error while building Keyknob")
        .run(|_app, event| {
            // Closing the window destroys it (hiding a WebKitGTK window on
            // Wayland + NVIDIA drops the compositor connection); Keyknob and
            // the knob keep running in the tray. Only "Quit" (exit code set) exits.
            if let RunEvent::ExitRequested { api, code, .. } = event {
                if code.is_none() {
                    api.prevent_exit();
                }
            }
        });
}
