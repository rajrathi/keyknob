use keyknob_core::transport::*;
use keyknob_core::Error;

fn cand(vid: u16, pid: u16, interface: i32, path: &str) -> DevCandidate {
    DevCandidate { vid, pid, interface, path: path.into() }
}

#[test]
fn picks_wired_interface_1() {
    let c = vec![cand(0x258a, 0x010c, 0, "/a"), cand(0x258a, 0x010c, 1, "/b")];
    assert_eq!(select_device(&c).unwrap(), "/b");
}

#[test]
fn nothing_plugged_in_is_not_connected() {
    assert!(matches!(select_device(&[cand(0x046d, 0xc548, 1, "/x")]), Err(Error::NotConnected)));
    assert!(matches!(select_device(&[]), Err(Error::NotConnected)));
}

#[test]
fn dongle_only_is_not_connected() {
    let e = select_device(&[cand(0x3554, 0xfa09, 1, "/d")]).unwrap_err();
    assert!(matches!(e, Error::NotConnected));
    assert!(e.to_string().contains("USB-C cable"));
}

#[test]
fn permission_errors_point_to_udev_rule() {
    let e = map_open_error("hidapi: Permission denied (13)");
    assert!(matches!(e, Error::PermissionDenied(_)));
    assert!(e.to_string().contains("70-keyknob.rules"));
    assert!(matches!(map_open_error("open failed: EACCES"), Error::PermissionDenied(_)));
    assert!(matches!(map_open_error("other"), Error::Hid(_)));
}

#[test]
fn macos_open_errors_say_what_to_do() {
    let e = map_open_error("hid_open_path: failed to open IOHIDDevice from mach entry: (0xE00002E2) (iokit/common) not permitted");
    assert!(matches!(e, Error::MacInputMonitoring(_)), "{e:?}");
    assert!(e.to_string().contains("Input Monitoring"));
    let e = map_open_error("hid_open_path: failed to open IOHIDDevice from mach entry: (0xE00002C5) (iokit/common) exclusive access and device already open");
    assert!(matches!(e, Error::DeviceBusy(_)), "{e:?}");
    assert!(e.to_string().contains("Karabiner"));
}
