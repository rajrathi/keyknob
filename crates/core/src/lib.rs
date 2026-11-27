//! Keyknob core: protocol and safety layer for the AULA F75 Pro (SinoWealth firmware).

pub mod action;
pub mod api;
pub mod backup;
pub mod catalog;
pub mod frame;
pub mod globe;
pub mod keyboard;
pub mod layer;
pub mod layout;
pub mod led;
pub mod macros;
pub mod report;
pub mod session;
pub mod transport;

/// Every error Keyknob's core can return. Display texts are user-facing.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("nothing to send (empty payload)")]
    EmptyPayload,
    #[error("payload too large for one transfer")]
    PayloadTooLarge,
    #[error("unexpected reply from the keyboard: {0}")]
    BadReply(String),
    #[error("key layer data looks wrong: {0}")]
    BadLayer(String),
    #[error("lighting settings block looks wrong (missing 5A A5 end marker)")]
    BadLedBlock,
    #[error("that would remove the last Fn key on layer {layer}, locking you out of the Fn layer (use --force to do it anyway)")]
    WouldRemoveLastFn { layer: u8 },
    #[error("slot 127 is reserved for the end-of-layer marker")]
    ReservedSlot,
    #[error("AULA F75 not found on USB. Connect the USB-C cable and set the switch to wired. (Settings can't be written over 2.4G or Bluetooth.)")]
    NotConnected,
    #[error("No permission to talk to the keyboard. Install the udev rule: sudo cp packaging/linux/70-keyknob.rules /etc/udev/rules.d/ && sudo udevadm control --reload && sudo udevadm trigger, then replug the cable. ({0})")]
    PermissionDenied(String),
    #[error("macOS blocked Keyknob from the keyboard. Open System Settings → Privacy & Security → Input Monitoring, turn Keyknob on, then click Reconnect. ({0})")]
    MacInputMonitoring(String),
    #[error("Another app is holding the keyboard for itself (usually Karabiner-Elements). Quit Karabiner-Elements from its menu-bar icon while you change keyboard settings, click Reconnect, and start it again afterwards. ({0})")]
    DeviceBusy(String),
    #[error("HID error: {0}")]
    Hid(String),
    #[error("layer {layer} did not read back as written; {}", if *restored { "the previous layer was restored" } else { "restoring the previous layer ALSO failed: run `keyknob restore <backup>`" })]
    VerifyFailed { layer: u8, restored: bool },
    #[error("file error: {0}")]
    Io(String),
    #[error("backup file error: {0}")]
    Json(String),
    #[error("{0}")]
    Parse(String),
}
