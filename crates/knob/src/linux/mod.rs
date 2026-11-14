//! Linux backend: evdev in, uinput out. Grabs only the keyboard's media-key
//! ("Consumer Control") nodes and mirrors whatever it doesn't swallow; reads
//! the keyboard nodes alongside the desktop for F15 and modifiers.

mod output;
pub use output::UinputOutput;

use crate::hub::{plan_attach_for, DevInfo, Hub, RawEvent, Role, Sink, EV_SYN, KNOWN_IDS};
use crate::rules::KnobConfig;
use crate::runner::Runner;
use evdev::uinput::VirtualDevice;
use evdev::{Device, InputEvent};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::{mpsc, Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

const RESCAN: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, Default, Serialize)]
pub struct BackendStatus {
    /// e.g. "BY Tech Gaming Keyboard Consumer Control (knob turns)"
    pub attached: Vec<String>,
    pub error: Option<String>,
}

pub struct BackendHandle {
    status: Arc<Mutex<BackendStatus>>,
}

impl BackendHandle {
    pub fn status(&self) -> BackendStatus {
        self.status.lock().map(|s| s.clone()).unwrap_or_default()
    }
}

enum Msg {
    Frame(String, Role, Vec<RawEvent>),
    Gone(String),
}

struct UinputSink(VirtualDevice);

impl Sink for UinputSink {
    fn emit(&mut self, evs: &[RawEvent]) {
        let v: Vec<InputEvent> = evs.iter().map(|e| InputEvent::new(e.kind, e.code, e.value)).collect();
        let _ = self.0.emit(&v);
    }
}

fn info(path: &std::path::Path, d: &Device) -> DevInfo {
    DevInfo {
        path: path.display().to_string(),
        name: d.name().unwrap_or("").to_string(),
        vendor: d.input_id().vendor(),
        product: d.input_id().product(),
        keys: d.supported_keys().map(|k| k.iter().map(|c| c.0).collect()).unwrap_or_default(),
    }
}

fn mirror(d: &Device) -> std::io::Result<UinputSink> {
    let mut b = VirtualDevice::builder()?.name("Keyknob passthrough");
    if let Some(k) = d.supported_keys() {
        b = b.with_keys(k)?;
    }
    if let Some(r) = d.supported_relative_axes() {
        b = b.with_relative_axes(r)?;
    }
    Ok(UinputSink(b.build()?))
}

/// Reads frames until the device goes away (or the hub stops listening).
fn reader(path: String, role: Role, mut dev: Device, tx: mpsc::Sender<Msg>) {
    let mut frame = Vec::new();
    loop {
        match dev.fetch_events() {
            Ok(events) => {
                for e in events {
                    let raw = RawEvent { kind: e.event_type().0, code: e.code(), value: e.value() };
                    if raw.kind == EV_SYN && raw.code == 0 {
                        if tx.send(Msg::Frame(path.clone(), role, std::mem::take(&mut frame))).is_err() {
                            return; // hub gone: dropping `dev` releases the grab
                        }
                    } else {
                        frame.push(raw);
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => {
                let _ = tx.send(Msg::Gone(path));
                return;
            }
        }
    }
}

fn describe(name: &str, role: Role) -> String {
    match role {
        Role::Grab => format!("{name} (knob turns)"),
        _ => format!("{name} (knob press, modifiers)"),
    }
}

pub fn spawn(config: Arc<RwLock<KnobConfig>>) -> BackendHandle {
    spawn_with(config, KNOWN_IDS.to_vec())
}

pub fn spawn_with(config: Arc<RwLock<KnobConfig>>, ids: Vec<(u16, u16)>) -> BackendHandle {
    let status = Arc::new(Mutex::new(BackendStatus::default()));
    let st = status.clone();
    std::thread::Builder::new()
        .name("keyknob-knob".into())
        .spawn(move || run(config, ids, st))
        .expect("spawn knob thread");
    BackendHandle { status }
}

fn set_status(st: &Mutex<BackendStatus>, attached: &HashMap<String, String>, error: Option<String>) {
    if let Ok(mut s) = st.lock() {
        let mut names: Vec<String> = attached.values().cloned().collect();
        names.sort();
        s.attached = names;
        s.error = error;
    }
}

fn run(config: Arc<RwLock<KnobConfig>>, ids: Vec<(u16, u16)>, st: Arc<Mutex<BackendStatus>>) {
    let out = match UinputOutput::new() {
        Ok(o) => o,
        Err(e) => {
            set_status(&st, &HashMap::new(), Some(format!("Can't create Keyknob's virtual input device (/dev/uinput): {e}")));
            return;
        }
    };
    let mut current = config.read().map(|c| c.clone()).unwrap_or_default();
    let mut hub = Hub::new(Runner::new(current.clone()), out);
    let (tx, rx) = mpsc::channel::<Msg>();
    let mut attached: HashMap<String, String> = HashMap::new();
    let mut next_scan = Instant::now();
    let mut error: Option<String> = None;
    loop {
        if Instant::now() >= next_scan {
            next_scan = Instant::now() + RESCAN;
            let mut devices: HashMap<String, Device> = HashMap::new();
            let mut scan = Vec::new();
            for (path, d) in evdev::enumerate() {
                let i = info(&path, &d);
                devices.insert(i.path.clone(), d);
                scan.push(i);
            }
            let have: HashSet<String> = attached.keys().cloned().collect();
            error = None;
            for (i, role) in plan_attach_for(&scan, &have, &ids) {
                let Some(mut d) = devices.remove(&i.path) else { continue };
                if role == Role::Grab {
                    let sink = match mirror(&d) {
                        Ok(s) => s,
                        Err(e) => {
                            error = Some(format!("Can't create the passthrough device: {e}"));
                            continue;
                        }
                    };
                    if let Err(e) = d.grab() {
                        error = Some(format!("Can't take over {}: {e}", i.name));
                        continue;
                    }
                    hub.attach_grabbed(&i.path, Box::new(sink));
                }
                attached.insert(i.path.clone(), describe(&i.name, role));
                let tx = tx.clone();
                let path = i.path.clone();
                let _ = std::thread::Builder::new().name("keyknob-reader".into()).spawn(move || reader(path, role, d, tx));
            }
            if attached.is_empty() && error.is_none() {
                error = Some(
                    "No AULA F75 input devices found. If the keyboard is plugged in, install Keyknob's udev rule (see the Knob tab).".into(),
                );
            }
            set_status(&st, &attached, error.clone());
        }
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(Msg::Frame(p, role, f)) => hub.on_frame(&p, role, &f),
            Ok(Msg::Gone(p)) => {
                hub.detach(&p);
                attached.remove(&p);
                set_status(&st, &attached, error.clone());
            }
            Err(_) => {}
        }
        if let Ok(c) = config.read() {
            if *c != current {
                current = c.clone();
                hub.set_config(current.clone());
            }
        }
    }
}
