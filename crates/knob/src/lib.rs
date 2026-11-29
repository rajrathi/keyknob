//! Keyknob knob helper: what the knob does, decided on the host.

pub mod action;
pub mod rules;
pub mod runner;
pub mod switcher;
pub mod hub;
pub mod karabiner;
pub mod machub;
pub mod macremap;
pub mod mackeys;
pub mod keys;
#[cfg(target_os = "linux")]
pub mod linux;
pub mod status;
pub mod system;
#[cfg(target_os = "macos")]
pub mod macos;

/// Starts the knob helper for this OS (Linux: evdev/uinput; macOS: event tap).
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn spawn_backend(config: std::sync::Arc<std::sync::RwLock<rules::KnobConfig>>) -> status::BackendHandle {
    #[cfg(target_os = "linux")]
    return linux::spawn(config);
    #[cfg(target_os = "macos")]
    return macos::spawn(config);
}
