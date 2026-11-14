// Keyknob desktop app: Tauri glue over keyknob_core::api.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use keyknob_core::api::{self, KeyDto, SlotDto, Status};
use keyknob_core::catalog::CatalogGroup;
use keyknob_core::session::{HidConnector, Session};
use keyknob_core::transport::{HidTransport, RealSleep};
use std::sync::{Mutex, MutexGuard};
use tauri::State;

type Sess = Session<HidTransport, RealSleep, HidConnector>;

/// One session; the mutex also serializes edits.
struct AppState(Mutex<Sess>);

impl AppState {
    fn lock(&self) -> MutexGuard<'_, Sess> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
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
    let backup_dir = dirs::data_dir().unwrap_or_else(|| ".".into()).join("keyknob");
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState(Mutex::new(Session::new(HidConnector, real_sleep, backup_dir))))
        .invoke_handler(tauri::generate_handler![
            connect,
            poll,
            get_layout,
            get_catalog,
            get_layer,
            get_factory_layer,
            set_key,
            backup_to,
            restore_from
        ])
        .run(tauri::generate_context!())
        .expect("error while running Keyknob");
}
