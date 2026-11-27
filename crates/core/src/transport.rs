//! Talking to the keyboard: a tiny trait so everything above it can be tested
//! with a mock, plus the real hidapi implementation.

use crate::Error;

pub const WIRED_VID: u16 = 0x258a;
pub const WIRED_PID: u16 = 0x010c;
pub const WIRED_INTERFACE: i32 = 1;
pub const DONGLE_VID: u16 = 0x3554;
pub const DONGLE_PID: u16 = 0xfa09;

pub trait FeatureTransport {
    fn send_feature(&mut self, buf: &[u8]) -> Result<(), Error>;
    /// `buf[0]` is preset to the report id by the caller.
    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize, Error>;
    /// Cheap check that the device is still plugged in (no I/O to the device).
    fn still_present(&mut self) -> bool {
        true
    }
}

pub trait Sleeper {
    fn sleep_ms(&self, ms: u64);
}

pub struct RealSleep;

impl Sleeper for RealSleep {
    fn sleep_ms(&self, ms: u64) {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
}

#[derive(Clone, Debug)]
pub struct DevCandidate {
    pub vid: u16,
    pub pid: u16,
    pub interface: i32,
    pub path: String,
}

/// Picks the wired keyboard's config interface. The 2.4G dongle alone is
/// reported as not connected: settings can't be written through it.
pub fn select_device(c: &[DevCandidate]) -> Result<String, Error> {
    c.iter()
        .find(|d| d.vid == WIRED_VID && d.pid == WIRED_PID && d.interface == WIRED_INTERFACE)
        .map(|d| d.path.clone())
        .ok_or(Error::NotConnected)
}

pub fn map_open_error(msg: &str) -> Error {
    let m = msg.to_ascii_lowercase();
    if m.contains("permission denied") || m.contains("eacces") {
        Error::PermissionDenied(msg.to_string())
    } else if m.contains("0xe00002e2") || m.contains("not permitted") {
        // macOS: TCC refused (keyboards need Input Monitoring)
        Error::MacInputMonitoring(msg.to_string())
    } else if m.contains("0xe00002c5") || m.contains("exclusive access") {
        Error::DeviceBusy(msg.to_string())
    } else {
        Error::Hid(msg.to_string())
    }
}

pub struct HidTransport {
    dev: hidapi::HidDevice,
    // Kept alive for as long as the device is open: on the C backends
    // (macOS/Windows) dropping the API context calls hid_exit(). Also used
    // to re-enumerate for `still_present`.
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    api: hidapi::HidApi,
    path: String,
}

impl HidTransport {
    pub fn open() -> Result<HidTransport, Error> {
        let api = hidapi::HidApi::new().map_err(|e| map_open_error(&e.to_string()))?;
        let cands: Vec<DevCandidate> = api
            .device_list()
            .map(|d| DevCandidate {
                vid: d.vendor_id(),
                pid: d.product_id(),
                interface: d.interface_number(),
                path: d.path().to_string_lossy().into_owned(),
            })
            .collect();
        let path = select_device(&cands)?;
        let cpath = std::ffi::CString::new(path.clone()).map_err(|e| Error::Hid(e.to_string()))?;
        let dev = api.open_path(&cpath).map_err(|e| map_open_error(&e.to_string()))?;
        Ok(HidTransport { dev, api, path })
    }
}

impl FeatureTransport for HidTransport {
    fn send_feature(&mut self, buf: &[u8]) -> Result<(), Error> {
        self.dev.send_feature_report(buf).map_err(|e| Error::Hid(e.to_string()))
    }
    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize, Error> {
        self.dev.get_feature_report(buf).map_err(|e| Error::Hid(e.to_string()))
    }
    fn still_present(&mut self) -> bool {
        // Linux: the hidraw node vanishes on unplug; checking it is far cheaper
        // than re-enumerating every HID device every 2 s.
        #[cfg(target_os = "linux")]
        {
            std::path::Path::new(&self.path).exists()
        }
        #[cfg(not(target_os = "linux"))]
        {
            self.refresh_and_find()
        }
    }
}

impl HidTransport {
    #[cfg(not(target_os = "linux"))]
    fn refresh_and_find(&mut self) -> bool {
        if self.api.refresh_devices().is_err() {
            return false;
        }
        let path = self.path.as_str();
        self.api.device_list().any(|d| d.path().to_string_lossy() == path)
    }
}
