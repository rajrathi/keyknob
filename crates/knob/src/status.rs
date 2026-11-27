//! What the knob backend reports to the app, on every OS.

use serde::Serialize;
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackendStatus {
    /// e.g. "BY Tech Gaming Keyboard Consumer Control (knob turns)"
    pub attached: Vec<String>,
    pub error: Option<String>,
    /// macOS: the privacy permission the helper is waiting for ("accessibility").
    pub needs_permission: Option<String>,
}

pub struct BackendHandle {
    pub(crate) status: Arc<Mutex<BackendStatus>>,
}

impl BackendHandle {
    pub fn status(&self) -> BackendStatus {
        self.status.lock().map(|s| s.clone()).unwrap_or_default()
    }
}
